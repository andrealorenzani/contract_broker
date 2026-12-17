// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani
// The API reference: draws a published OpenAPI document as operations grouped by tag, with their
// parameters, request body, responses and schemas.
//
// The document is untrusted: it is shown with text nodes only, none of its addresses becomes a
// link or is loaded, only references inside the document are followed, and depth, size and the
// number of elements are bounded.
"use strict";

const METHODS = ["get", "put", "post", "delete", "options", "head", "patch", "trace"];
// Nested schema levels drawn, and followed references in a row.
const MAX_DEPTH = 8;
const MAX_HOPS = 16;
// Schema rows of one operation or of one named schema.
const MAX_ROWS = 2000;
const MAX_OPERATIONS = 1000;
const MAX_SCHEMAS = 1000;
// Entries of a short list: parameters, responses, content types, allowed values.
const MAX_ENTRIES = 100;
const MAX_TEXT = 4000;
const MAX_EXAMPLE = 20000;
// Values of one generated example.
const MAX_VALUES = 500;

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
// A member the document itself has: never one inherited by every object.
const own = (value, key) =>
  (value !== null && typeof value === "object" && Object.hasOwn(value, key)
    ? value[key] : undefined);
const members = (value) => (isObject(value) ? Object.entries(value) : []);
const items = (value) => (Array.isArray(value) ? value.slice(0, MAX_ENTRIES) : []);

function clip(value, max = MAX_TEXT) {
  const text = typeof value === "string" ? value
    : typeof value === "number" || typeof value === "boolean" ? String(value) : "";
  return text.length > max ? text.slice(0, max) + "..." : text;
}

// A value of the document written as JSON, on one line unless `indent` is given.
function json(value, max = 200, indent) {
  return clip(JSON.stringify(value, null, indent) ?? "", max);
}

// What a reference inside the document points to; nothing for any other address.
function resolve(document_, reference) {
  if (typeof reference !== "string" || !reference.startsWith("#/")) return undefined;
  let found = document_;
  for (const part of reference.slice(2).split("/")) {
    found = own(found, part.replaceAll("~1", "/").replaceAll("~0", "~"));
  }
  return found;
}

// An object of the document, through the references that stand for it.
function follow(document_, value) {
  let found = value;
  for (let hop = 0; hop < MAX_HOPS && typeof own(found, "$ref") === "string"; hop += 1) {
    found = resolve(document_, found.$ref);
  }
  return isObject(found) ? found : {};
}

const refName = (reference) => clip(reference.slice(reference.lastIndexOf("/") + 1), 100)
  .replaceAll("~1", "/").replaceAll("~0", "~");

// Words for the type of a schema, such as "array of Room" or "string (uuid)".
function typeText(schema, depth = 0) {
  if (!isObject(schema)) return "any";
  if (typeof schema.$ref === "string") return refName(schema.$ref);
  const type = own(schema, "type");
  const named = Array.isArray(type) ? items(type).map((t) => clip(t, 30)).join(" or ")
    : clip(type, 30);
  const format = clip(own(schema, "format"), 40);
  if (named === "array" || own(schema, "items") !== undefined) {
    return "array of " + (depth < 4 ? typeText(own(schema, "items"), depth + 1) : "...");
  }
  if (named) return format ? named + " (" + format + ")" : named;
  if (own(schema, "properties")) return "object";
  for (const [key, words] of [["allOf", "all of"], ["oneOf", "one of"], ["anyOf", "any of"]]) {
    if (Array.isArray(own(schema, key))) return words;
  }
  return Array.isArray(own(schema, "enum")) ? "enum" : "any";
}

// The nested schemas of a schema: the name shown, the schema and whether it is required.
function parts(schema) {
  const found = [];
  const required = new Set(items(own(schema, "required")));
  const properties = members(own(schema, "properties"));
  for (const [name, value] of properties.slice(0, MAX_ROWS)) {
    found.push([name, value, required.has(name)]);
  }
  const rest = own(schema, "additionalProperties");
  if (isObject(rest)) found.push(["(any other key)", rest, false]);
  for (const [key, words] of [["allOf", "all of"], ["oneOf", "one of"], ["anyOf", "any of"]]) {
    items(own(schema, key)).forEach((value, i) => {
      found.push([words + " #" + (i + 1), value, false]);
    });
  }
  if (own(schema, "not") !== undefined) found.push(["not", schema.not, false]);
  if (own(schema, "items") !== undefined) found.push(["items", schema.items, false]);
  return found;
}

// The state of one drawing: the document, the anchors of its named schemas and the rows left.
function drawing(document_, anchors) {
  return { document: document_, anchors, rows: MAX_ROWS, cut: false };
}

// Follows the references of a schema, keeping those already open on this branch.
function deref(context, schema, trail) {
  let found = schema;
  const open = new Set(trail);
  let name = null;
  for (let hop = 0; hop < MAX_HOPS; hop += 1) {
    const reference = own(found, "$ref");
    if (typeof reference !== "string") {
      return { schema: isObject(found) ? found : {}, name, trail: open };
    }
    if (!reference.startsWith("#/")) {
      return { note: "external reference, not loaded: " + clip(reference, 200), name, trail: open };
    }
    name = name || reference;
    if (open.has(reference)) return { note: "see " + refName(reference), name, trail: open };
    open.add(reference);
    found = resolve(context.document, reference);
    if (found === undefined) {
      return { note: "reference not found: " + clip(reference, 200), name, trail: open };
    }
  }
  return { note: "too many references", name, trail: open };
}

// A type, linked to the named schema it comes from when the document has one.
function typeLabel(context, schema, reference) {
  const text = typeText(schema);
  let target = reference;
  for (let item = schema, depth = 0; !target && isObject(item) && depth < 4; depth += 1) {
    target = typeof item.$ref === "string" ? item.$ref : null;
    item = own(item, "items");
  }
  const anchor = target && context.anchors.get(target);
  const node = anchor ? link("#" + anchor, text) : element("span", text);
  node.className = "type";
  return node;
}

function chip(text, kind) {
  const node = element("span", text);
  node.className = "fact" + (kind ? " " + kind : "");
  return node;
}

// The limits and examples of a schema, and its allowed values.
function facts(schema) {
  const found = [];
  for (const flag of ["nullable", "readOnly", "writeOnly", "uniqueItems"]) {
    if (own(schema, flag) === true) found.push(chip(flag));
  }
  if (own(schema, "deprecated") === true) found.push(chip("deprecated", "old"));
  for (const key of ["default", "const", "minimum", "maximum", "minLength", "maxLength",
    "minItems", "maxItems", "pattern", "example"]) {
    if (own(schema, key) !== undefined) found.push(chip(key + ": " + json(schema[key])));
  }
  const values = items(own(schema, "enum"));
  if (values.length) {
    const list = element("span", "allowed: ");
    list.className = "enum";
    list.append(...values.map((value) => element("code", json(value, 80))));
    found.push(list);
  }
  return found;
}

function description(value, tag = "p") {
  const text = clip(value);
  if (!text) return null;
  const node = element(tag, text);
  node.className = "text";
  return node;
}

const present = (...nodes) => nodes.filter(Boolean);

// One row of a schema and, below it, the rows of its nested schemas.
function schemaRow(context, name, schema, required, depth, trail) {
  if (context.rows <= 0) {
    context.cut = true;
    return null;
  }
  context.rows -= 1;
  const at = deref(context, schema, trail);
  const line = element("div");
  line.className = "field";
  const title = element("code", clip(name, 200));
  title.className = "name";
  line.append(title, typeLabel(context, schema, at.name));
  if (required) line.append(chip("required", "required"));
  const entry = element("li");
  if (at.note) {
    line.append(chip(at.note));
    entry.append(line);
    return entry;
  }
  let target = at.schema;
  let open = at.trail;
  line.append(...facts(target));
  const about = description(own(schema, "description") ?? own(target, "description"), "div");
  // An array shows the fields of its items directly.
  for (let hop = 0; hop < MAX_DEPTH && own(target, "items") !== undefined; hop += 1) {
    const inner = deref(context, target.items, open);
    if (inner.note) {
      line.append(chip(inner.note));
      target = {};
    } else {
      target = inner.schema;
      open = inner.trail;
      if (own(target, "items") === undefined) line.append(...facts(target));
    }
  }
  const nested = parts(target);
  if (!nested.length || depth >= MAX_DEPTH) {
    if (nested.length) line.append(chip("deeper levels not shown"));
    entry.append(...present(line, about));
    return entry;
  }
  const box = element("details");
  box.open = depth < 2;
  const summary = element("summary");
  summary.append(line);
  const list = element("ul");
  for (const [childName, child, needed] of nested) {
    const made = schemaRow(context, childName, child, needed, depth + 1, open);
    if (!made) break;
    list.append(made);
  }
  box.append(...present(summary, about, list));
  entry.append(box);
  return entry;
}

function schemaTree(context, schema, name = "body") {
  const tree = element("ul");
  tree.className = "tree";
  const made = schemaRow(context, name, schema, false, 0, new Set());
  if (made) tree.append(made);
  if (context.cut) tree.append(element("li", "More is not shown: open the full document."));
  return tree;
}

// An example made from a schema, from its own examples and defaults where it has them.
function example(context, schema, depth, trail, budget) {
  if (budget.left <= 0 || depth > MAX_DEPTH) return "...";
  budget.left -= 1;
  const at = deref(context, schema, trail);
  if (at.note) return at.name ? "<" + refName(at.name) + ">" : null;
  const found = at.schema;
  for (const key of ["example", "default", "const"]) {
    if (own(found, key) !== undefined) return found[key];
  }
  for (const key of ["examples", "enum"]) {
    if (Array.isArray(own(found, key)) && found[key].length) return found[key][0];
  }
  const next = (inner) => example(context, inner, depth + 1, at.trail, budget);
  if (Array.isArray(own(found, "allOf"))) {
    const made = items(found.allOf).map(next).filter(isObject);
    return Object.fromEntries(made.flatMap((value) => Object.entries(value)));
  }
  for (const key of ["oneOf", "anyOf"]) {
    if (Array.isArray(own(found, key)) && found[key].length) return next(found[key][0]);
  }
  let type = own(found, "type");
  if (Array.isArray(type)) type = type.find((one) => one !== "null");
  if (own(found, "items") !== undefined || type === "array") return [next(own(found, "items"))];
  if (own(found, "properties") !== undefined || type === "object") {
    const fields = members(own(found, "properties")).slice(0, MAX_ENTRIES);
    return Object.fromEntries(fields.map(([name, value]) => [name, next(value)]));
  }
  if (type === "integer" || type === "number") return own(found, "minimum") ?? 0;
  if (type === "boolean") return true;
  if (type !== "string") return null;
  const samples = {
    "date-time": "2026-01-31T12:00:00Z",
    date: "2026-01-31",
    uuid: "3fa85f64-5717-4562-b3fc-2c963f66afa6",
    email: "user@example.com",
  };
  return own(samples, own(found, "format")) ?? "string";
}

// The example the document gives for a content type, or one made from its schema.
function sample(context, media) {
  if (own(media, "example") !== undefined) return { value: media.example, given: true };
  for (const [, entry] of members(own(media, "examples")).slice(0, 1)) {
    const found = follow(context.document, entry);
    if (own(found, "value") !== undefined) return { value: found.value, given: true };
  }
  if (own(media, "schema") === undefined) return null;
  const budget = { left: MAX_VALUES };
  return { value: example(context, media.schema, 0, new Set(), budget), given: false };
}

// Two views of one body, as buttons: the example and the schema.
function views(context, media) {
  const box = element("div");
  box.className = "views";
  const made = sample(context, media);
  const panes = [];
  if (made) {
    const text = typeof made.value === "string" ? clip(made.value, MAX_EXAMPLE)
      : json(made.value, MAX_EXAMPLE, 2);
    const pane = element("pre", text);
    pane.tabIndex = 0;
    panes.push([made.given ? "Example" : "Example value", pane]);
  }
  if (own(media, "schema") !== undefined) {
    panes.push(["Schema", schemaTree(context, media.schema)]);
  }
  if (!panes.length) return box;
  const tabs = element("div");
  tabs.className = "tabs";
  const show = (chosen) => {
    panes.forEach(([, pane], i) => {
      pane.hidden = i !== chosen;
      tabs.children[i].setAttribute("aria-pressed", String(i === chosen));
    });
  };
  panes.forEach(([label], i) => {
    const tab = element("button", label);
    tab.type = "button";
    tab.addEventListener("click", () => show(i));
    tabs.append(tab);
  });
  box.append(tabs, ...panes.map(([, pane]) => pane));
  // The schema first: it names every field.
  show(panes.length - 1);
  return box;
}

function content(context, value) {
  const found = [];
  for (const [type, media] of members(value).slice(0, 10)) {
    const head = element("div");
    head.className = "media";
    head.append(element("code", clip(type, 100)));
    if (own(media, "schema") !== undefined) head.append(typeLabel(context, media.schema, null));
    found.push(head, views(context, media));
  }
  return found;
}

function table(headings, lines) {
  const box = element("div");
  box.className = "scroll";
  const made = element("table");
  const head = element("thead");
  const titles = element("tr");
  titles.append(...headings.map((text) => element("th", text)));
  head.append(titles);
  const body = element("tbody");
  body.append(...lines);
  made.append(head, body);
  box.append(made);
  return box;
}

// The parameters of the path, replaced by those of the operation of the same name and place.
function parameters(context, shared, operation) {
  const found = new Map();
  for (const value of [...items(shared), ...items(own(operation, "parameters"))]) {
    const parameter = follow(context.document, value);
    found.set(json([own(parameter, "in"), own(parameter, "name")]), parameter);
  }
  return [...found.values()];
}

function parameterRows(context, list) {
  return list.map((parameter) => {
    const name = element("code", clip(own(parameter, "name"), 200));
    name.className = "name";
    const first = [name];
    if (own(parameter, "required") === true) first.push(chip("required", "required"));
    if (own(parameter, "deprecated") === true) first.push(chip("deprecated", "old"));
    const schema = own(parameter, "schema")
      ?? own(members(own(parameter, "content"))[0]?.[1], "schema");
    const target = deref(context, schema, new Set());
    const inner = target.schema && own(target.schema, "items") !== undefined
      ? deref(context, target.schema.items, target.trail).schema : undefined;
    const about = present(
      description(own(parameter, "description"), "div"),
      ...facts(target.schema ?? {}),
      ...facts(inner ?? {}),
      own(parameter, "example") !== undefined
        ? chip("example: " + json(parameter.example)) : null,
    );
    return row(first, chip(clip(own(parameter, "in"), 20), "place"),
      typeLabel(context, schema, null), about);
  });
}

function heading(text) {
  return element("h4", text);
}

function responses(context, value) {
  return members(value).slice(0, MAX_ENTRIES).map(([code, entry]) => {
    const response = follow(context.document, entry);
    const box = element("div");
    box.className = "response";
    const head = element("div");
    head.className = "response-head";
    const status = element("span", clip(code, 10));
    status.className = "status s" + (/^[1-5]/.test(code) ? code[0] : "0");
    head.append(...present(status, description(own(response, "description"), "span")));
    box.append(head);
    const headers = members(own(response, "headers")).slice(0, MAX_ENTRIES);
    if (headers.length) {
      box.append(table(["Header", "Type", "Description"], headers.map(([name, header]) => {
        const found = follow(context.document, header);
        return row(element("code", clip(name, 200)), typeLabel(context, own(found, "schema"), null),
          clip(own(found, "description")));
      })));
    }
    box.append(...content(context, own(response, "content")));
    return box;
  });
}

// The names of the schemes that protect an operation.
function security(document_, operation) {
  const rules = own(operation, "security") ?? own(document_, "security");
  const names = items(rules).flatMap((rule) => members(rule).map(([name]) => clip(name, 100)));
  return [...new Set(names)];
}

// Everything below the line of an operation; drawn when it is first opened.
function operationBody(model, entry) {
  const context = drawing(model.document, model.anchors);
  const { operation } = entry;
  const body = element("div");
  body.className = "op-body";
  body.append(...present(description(own(operation, "description"))));
  const notes = element("p");
  notes.className = "muted notes";
  const identifier = clip(own(operation, "operationId"), 200);
  if (identifier) notes.append("Operation ", element("code", identifier));
  const schemes = security(model.document, operation);
  if (schemes.length) notes.append(" Security: " + schemes.join(", "));
  if (notes.childNodes.length) body.append(notes);
  if (entry.callers.length) {
    const called = element("p", "Called by ");
    called.className = "called";
    called.append(...entry.callers.map(
      (name) => link("/services/" + segment(name), name)));
    body.append(called);
  }
  body.append(heading("Parameters"));
  const list = parameters(context, entry.shared, operation);
  body.append(list.length
    ? table(["Name", "In", "Type", "Description"], parameterRows(context, list))
    : element("p", "No parameters."));
  const request = follow(model.document, own(operation, "requestBody"));
  if (Object.keys(request).length) {
    const title = heading("Request body");
    if (own(request, "required") === true) title.append(" ", chip("required", "required"));
    body.append(...present(title, description(own(request, "description"))),
      ...content(context, own(request, "content")));
  }
  body.append(heading("Responses"), ...responses(context, own(operation, "responses")));
  return body;
}

// A path with its parameters marked.
function pathText(path) {
  const node = element("code");
  node.className = "path";
  for (const piece of clip(path, 400).split(/(\{[^{}]*\})/)) {
    if (!piece) continue;
    if (piece.startsWith("{")) {
      const variable = element("span", piece);
      variable.className = "variable";
      node.append(variable);
    } else {
      node.append(piece);
    }
  }
  return node;
}

// A method and a path without the names of its parameters, to match one against another.
const signature = (method, path) =>
  method.toUpperCase() + " " + String(path).replace(/\{[^{}]*\}/g, "{}");

function operationCard(model, entry, id) {
  const card = element("details");
  card.className = "op " + entry.method;
  card.id = id;
  const summary = element("summary");
  const method = element("span", entry.method.toUpperCase());
  method.className = "method " + entry.method;
  summary.append(method, pathText(entry.path));
  const words = element("span", clip(own(entry.operation, "summary"), 200));
  words.className = "op-summary";
  summary.append(words);
  if (own(entry.operation, "deprecated") === true) {
    card.classList.add("deprecated");
    summary.append(chip("deprecated", "old"));
  }
  if (security(model.document, entry.operation).length) {
    const lock = byId("ref-lock").content.cloneNode(true);
    summary.append(lock);
  }
  if (entry.callers.length) {
    const count = entry.callers.length;
    summary.append(chip(count + (count === 1 ? " caller" : " callers")));
  }
  card.append(summary);
  card.render = () => {
    if (card.children.length === 1) card.append(operationBody(model, entry));
  };
  card.addEventListener("toggle", () => {
    if (card.open) card.render();
  });
  return card;
}

// The operations of the document, in the order of its paths.
function operations(document_, callers) {
  const found = [];
  for (const [path, value] of members(own(document_, "paths"))) {
    const item = follow(document_, value);
    for (const method of METHODS) {
      const operation = own(item, method);
      if (!isObject(operation)) continue;
      if (found.length === MAX_OPERATIONS) return { found, cut: true };
      found.push({
        method,
        path,
        operation,
        shared: own(item, "parameters"),
        callers: callers.get(signature(method, path)) ?? [],
      });
    }
  }
  return { found, cut: false };
}

// The operations of each tag: the declared tags first, in their order; `default` last.
function byTag(document_, list) {
  const groups = new Map();
  const about = new Map();
  for (const tag of items(own(document_, "tags"))) {
    const name = clip(own(tag, "name"), 100);
    if (!name) continue;
    groups.set(name, []);
    about.set(name, own(tag, "description"));
  }
  const untagged = [];
  for (const entry of list) {
    const tags = items(own(entry.operation, "tags")).map((tag) => clip(tag, 100)).filter(Boolean);
    if (!tags.length) untagged.push(entry);
    for (const tag of new Set(tags.slice(0, 5))) {
      if (!groups.has(tag)) groups.set(tag, []);
      groups.get(tag).push(entry);
    }
  }
  if (untagged.length) groups.set("default", [...(groups.get("default") ?? []), ...untagged]);
  return [...groups].filter(([, entries]) => entries.length)
    .map(([name, entries]) => ({ name, entries, about: about.get(name) }));
}

function schemaCard(model, name, schema, id) {
  const card = element("details");
  card.className = "model";
  card.id = id;
  const summary = element("summary");
  const title = element("code", clip(name, 200));
  title.className = "name";
  summary.append(title, chip(typeText(schema)));
  card.append(summary);
  card.render = () => {
    if (card.children.length > 1) return;
    const context = drawing(model.document, model.anchors);
    card.append(schemaTree(context, schema, name));
  };
  card.addEventListener("toggle", () => {
    if (card.open) card.render();
  });
  return card;
}

function referenceHeader(service, version, document_) {
  const box = element("section");
  box.className = "card ref-head";
  const info = own(document_, "info") ?? {};
  const title = element("h2", clip(own(info, "title"), 200) || service);
  const badges = element("p");
  badges.className = "badges";
  badges.append(badge("version " + version, "ok"));
  if (own(info, "version") !== undefined) {
    badges.append(badge("API " + clip(info.version, 60)));
  }
  badges.append(badge("OpenAPI " + clip(own(document_, "openapi"), 20)));
  // The four buttons of the service, from the template of the page.
  const targets = {
    service: "/services/" + segment(service),
    map: "/map?service=" + segment(service),
    endpoints: "/teams?service=" + segment(service) + "#service-" + segment(service),
    document: API + "/services/" + segment(service) + "/versions/" + segment(version) + "/endpoints",
  };
  const actions = byId("ref-actions").content.cloneNode(true);
  for (const node of actions.querySelectorAll("button")) {
    node.addEventListener("click", () => location.assign(targets[node.dataset.target]));
  }
  box.append(...present(title, badges, description(own(info, "description")), actions));
  const servers = items(own(document_, "servers"))
    .map((server) => clip(own(server, "url"), 300)).filter(Boolean);
  if (servers.length) {
    // Shown as text: an address of the document is never followed.
    const line = element("p", "Servers: ");
    line.className = "muted";
    line.append(...servers.map((address) => element("code", address)));
    box.append(line);
  }
  return box;
}

// Draws the whole document into `target`.
function drawReference(target, service, version, document_, callers) {
  const schemas = members(own(own(document_, "components"), "schemas")).slice(0, MAX_SCHEMAS);
  const anchors = new Map(schemas.map(([name], i) => [
    "#/components/schemas/" + name.replaceAll("~", "~0").replaceAll("/", "~1"), "schema-" + i,
  ]));
  const model = { document: document_, anchors };
  const { found, cut } = operations(document_, callers);
  const groups = byTag(document_, found);
  const index = element("nav");
  index.className = "tag-index";
  index.setAttribute("aria-label", "Tags");
  const sections = [];
  let next = 0;
  groups.forEach((group, i) => {
    const anchor = link("#tag-" + i, group.name);
    anchor.append(chip(String(group.entries.length)));
    index.append(anchor);
    const section = element("section");
    section.className = "tag";
    section.id = "tag-" + i;
    const title = element("h3", group.name);
    section.append(...present(title, description(group.about)));
    for (const entry of group.entries) {
      const card = operationCard(model, entry, "op-" + next);
      card.dataset.signature = signature(entry.method, entry.path);
      card.dataset.words = [entry.method, entry.path, clip(own(entry.operation, "summary"), 200),
        group.name].join(" ").toLowerCase();
      section.append(card);
      next += 1;
    }
    sections.push(section);
  });
  if (!groups.length) sections.push(element("p", "The document declares no operation."));
  if (cut) sections.push(element("p", "More operations are not shown: open the full document."));
  if (schemas.length) {
    index.append(link("#schemas", "Schemas"));
    const section = element("section");
    section.className = "models";
    section.id = "schemas";
    section.append(element("h3", "Schemas"), ...schemas.map(
      ([name, schema], i) => schemaCard(model, name, schema, "schema-" + i)));
    sections.push(section);
  }
  target.replaceChildren(referenceHeader(service, version, document_), index, ...sections);
}

function openCard(card) {
  if (!card || !card.render) return;
  card.render();
  card.open = true;
}

// Opens what the address names: a schema, or an operation as "GET /path".
function showAnchor() {
  let wanted = location.hash.slice(1);
  try {
    wanted = decodeURIComponent(wanted);
  } catch {
    // A "%" that starts no escape is part of the path.
  }
  if (!wanted) return;
  let card = document.getElementById(wanted);
  const space = wanted.indexOf(" ");
  if (!card && space > 0) {
    const sought = signature(wanted.slice(0, space), wanted.slice(space + 1));
    card = [...document.querySelectorAll(".op")]
      .find((entry) => entry.dataset.signature === sought);
  }
  if (!card) return;
  openCard(card);
  card.scrollIntoView();
}

function filterOperations() {
  const wanted = byId("ref-filter").value.trim().toLowerCase();
  for (const section of document.querySelectorAll("section.tag")) {
    let shown = 0;
    for (const card of section.querySelectorAll(".op")) {
      card.hidden = !card.dataset.words.includes(wanted);
      if (!card.hidden) shown += 1;
    }
    section.hidden = !shown;
  }
}

// The services that call each operation of this one, by method and path.
function callersOf(map, service) {
  const found = new Map();
  for (const line of map.calls.filter((call) => call.callee === service)) {
    for (const { endpoint } of line.endpoints) {
      const space = endpoint.indexOf(" ");
      const key = signature(endpoint.slice(0, space), endpoint.slice(space + 1));
      found.set(key, [...new Set([...(found.get(key) ?? []), line.caller])]);
    }
  }
  return found;
}

const referenceAddress = (service, version) =>
  "/api/reference?service=" + segment(service) + (version ? "&version=" + segment(version) : "");

async function showReference() {
  const query = new URLSearchParams(location.search);
  const service = query.get("service") ?? "";
  const { services } = await call("GET", "/services");
  fill(byId("ref-service"), [option("", "Choose a service")], services.map((s) => s.name));
  byId("ref-service").value = service;
  const target = byId("reference");
  if (!service) {
    const list = element("ul");
    list.className = "chips";
    list.append(...services.map((s) => {
      const entry = element("li");
      entry.append(link(referenceAddress(s.name), s.name));
      return entry;
    }));
    target.replaceChildren(element("p", "Choose a service to read its API."), list);
    return;
  }
  const { versions } = await call("GET", "/services/" + segment(service) + "/versions");
  const documented = versions.filter((v) => v.endpointsPublishedAt).map((v) => v.version);
  const version = query.get("version") || documented[0];
  fill(byId("ref-version"), [], documented);
  if (!version) {
    target.replaceChildren(element("p", service + " has published no API document."));
    return;
  }
  byId("ref-version").value = version;
  const [document_, map] = await Promise.all([
    call("GET", "/services/" + segment(service) + "/versions/" + segment(version) + "/endpoints"),
    call("GET", "/map"),
  ]);
  drawReference(target, service, version, document_, callersOf(map, service));
  byId("ref-tools").hidden = false;
  showAnchor();
}

byId("ref-choose").addEventListener("submit", (event) => event.preventDefault());
byId("ref-service").addEventListener("change", () => {
  location.assign(referenceAddress(byId("ref-service").value));
});
byId("ref-version").addEventListener("change", () => {
  location.assign(referenceAddress(byId("ref-service").value, byId("ref-version").value));
});
byId("ref-filter").addEventListener("input", filterOperations);
byId("ref-expand").addEventListener("click", () => {
  document.querySelectorAll(".op:not([hidden])").forEach(openCard);
});
byId("ref-collapse").addEventListener("click", () => {
  document.querySelectorAll(".op, .model").forEach((card) => {
    card.open = false;
  });
});
window.addEventListener("hashchange", showAnchor);
attempt(showReference);
