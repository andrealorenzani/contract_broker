#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Andrea Lorenzani
"""Writes the libraries table and the timeline of the project page (REQ-180).

    scripts/page-data.py [--release X.Y.Z]   writes the two blocks of github_page/index.html
    scripts/page-data.py --check             fails when a block is not what would be written

Versions of libraries come from Cargo.toml, Cargo.lock and the POMs; the versions of the
timeline and their dates from the release notes, which are the changelog of each release.
Only the words are kept here: what each library is for, as its own package states it, and the
sentence about each version. Writing takes the newest release; checking takes the release
the page names, so a new snapshot does not make an unchanged page wrong.
"""

import argparse
import html
import re
import sys
import tomllib
import xml.etree.ElementTree as ElementTree
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UNSTATED = "not stated by the package"

# name, what it is for, copyright holder, licence
BROKER = [
    ("argon2", "Pure Rust implementation of the Argon2 password hashing function with support for the Argon2d, Argon2i, and Argon2id algorithmic variants", "Copyright (c) 2021-2026 The RustCrypto Project Developers", "MIT OR Apache-2.0"),
    ("askama", "Type-safe, compiled Jinja-like templates for Rust", "Copyright (c) 2017-2020 Dirkjan Ochtman", "MIT OR Apache-2.0"),
    ("aws-sdk-dynamodb", "AWS SDK for Amazon DynamoDB", "Copyright 2018-2020 Amazon.com, Inc. or its affiliates. All Rights Reserved.", "Apache-2.0"),
    ("axum", "HTTP routing and request handling library that focuses on ergonomics and modularity", "Copyright (c) 2019 axum Contributors", "MIT"),
    ("clap", "A simple to use, efficient, and full-featured Command Line Argument Parser", "Copyright (c) Individual contributors", "MIT OR Apache-2.0"),
    ("rcgen", "Rust X.509 certificate generator", "Copyright (c) 2019-2026 est31 and contributors", "MIT OR Apache-2.0"),
    ("redis", "Redis driver for Rust.", "Copyright (c) 2022 by redis-rs contributors", "BSD-3-Clause"),
    ("rmcp", "Rust SDK for Model Context Protocol", "Copyright (c) 2024-2025 Model Context Protocol a Series of LF Projects, LLC.", "Apache-2.0"),
    ("rustls", "Rustls is a modern TLS library written in Rust.", "Copyright (c) 2016 Joseph Birr-Pixton", "Apache-2.0 OR ISC OR MIT"),
    ("scylla", "Async CQL driver for Rust, optimized for ScyllaDB, fully compatible with Apache Cassandra™", UNSTATED, "MIT OR Apache-2.0"),
    ("serde", "A generic serialization/deserialization framework", UNSTATED, "MIT OR Apache-2.0"),
    ("serde_json", "A JSON serialization file format", UNSTATED, "MIT OR Apache-2.0"),
    ("sqlx", "The Rust SQL Toolkit. An async, pure Rust SQL crate featuring compile-time checked queries without a DSL. Supports PostgreSQL, MySQL, and SQLite.", "Copyright (C) SQLx Contributors", "MIT OR Apache-2.0"),
    ("tokio", "An event-driven, non-blocking I/O platform for writing asynchronous I/O backed applications.", "Copyright (c) Tokio Contributors", "MIT"),
    ("x509-parser", "Parser for the X.509 v3 format (RFC 5280 certificates)", "Copyright (c) 2017 Pierre Chifflier", "MIT OR Apache-2.0"),
]

# name, property of java/pom.xml that holds its version, then as above
PLUGIN = [
    ("jackson-databind", "jackson.version", "General data-binding functionality for Jackson: works on core streaming API", "Copyright 2007-, Tatu Saloranta", "Apache License 2.0"),
    ("jackson-dataformat-yaml", "jackson.version", "Support for reading and writing YAML-encoded data via Jackson abstractions.", "Copyright 2007-, Tatu Saloranta", "Apache License 2.0"),
    ("swagger-parser-v3", "swagger-parser.version", "The package gives only its name as description; the plugin uses it to read OpenAPI documents", UNSTATED, "Apache License 2.0"),
    ("swagger-parser-v2-converter", "swagger-parser.version", "The package gives only its name as description; the plugin uses it to read Swagger 2 documents", UNSTATED, "Apache License 2.0"),
    ("asm", "asm.version", "ASM, a very small and fast Java bytecode manipulation framework", "not stated by the package (organization: OW2)", "BSD-3-Clause"),
    ("asm-tree", "asm.version", "Tree API of ASM, a very small and fast Java bytecode manipulation framework", "not stated by the package (organization: OW2)", "BSD-3-Clause"),
]

# The sentence about a version, as HTML. A version without one gets a line of its release notes.
SENTENCES = {
    "1.2.2": "The second release, &ldquo;production-ready UI and functionalities&rdquo;: library updates, a yanked serde version replaced, the storage code split into smaller modules with the same behaviour, and the documents compacted.",
    "1.2.1": "Faster test runs with no test removed, and the Java tests pass on recent JDKs while the plugins stay Java 17 bytecode; not visible to users.",
    "1.2.0": "The service page shows a test badge, the last five verification runs and the full run list, and reports a service as faulty; <code>Add external API</code> imports Swagger and OpenAPI files in bulk; long lists are paged; optional retention of verification runs and audit history, off by default.",
    "1.1.0": "A new interface: a side menu for each top-menu entry, six Configuration areas, History areas, a service page and a view-only API reference; fault severity and description in REST, MCP and the command line; response fields of HttpClient 5 and Camel calls; one build feature per database engine.",
    "1.0.3": "Builds and tests run under a memory limit; not visible to users.",
    "1.0.2": "An uploaded document nested too deeply is refused instead of accepted, and a security update of the JSON library.",
    "1.0.1": "Certificates made, renewed and reloaded from the configuration page; plain HTTP only on 127.0.0.1 and off by default; trusted proxies and a per-address sign-in limit; a Gradle plugin; Kotlin classes, Camel 3 and Camel YAML routes analysed; outages declared through MCP.",
    "0.6.1": "The first release, &ldquo;Broker and plugin for Maven Camel and Spring&rdquo;. Every connection that leaves the machine is encrypted: the broker serves HTTPS only, plain HTTP stays on 127.0.0.1, the command <code>contract_broker certificate</code> makes the local certificate, and the Maven plugin accepts a plain broker URL only to 127.0.0.1.",
    "0.6.0": "Community documents (code of conduct, contributing, security policy, support), Apache Camel 4 without Spring Boot, Camel routes in XML, a splash screen with the changes of each version, and this page.",
    "0.5.0": "Apache Camel 4, Apache HttpClient 5 and Retrofit calls are analysed by the Maven plugin; a Camel example; HTTP and HTTPS on localhost with a CA certificate; a shorter README with usage steps.",
    "0.4.2": "Fix of the dependency scan of the continuous integration and an update of Guava to a fixed version.",
    "0.4.1": "Hardening: sign-in lock and registration limit, TLS for remote database connections, audit of configuration changes, certificate reload, a health route.",
    "0.4.0": "Teams own their services and register them with their write token; Teams, Map, API and History pages; rules for the plain HTTP listener.",
    "0.3.0": "Six database engines and an in-memory store; the outage endpoint with the affected components; the audit history.",
    "0.2.0": "Double-click start with the browser interface over local HTTPS, database set-up, service aliases, the interaction map with faulty services, REST API and MCP.",
    "0.1.1": "A fix of the continuous integration for Maven Central rate limits; not visible to users.",
    "0.1.0": "Accounts with four roles, the configuration page, HTTPS with TLS 1.3 only, and the container image.",
    "0.0.1": "The first version: the broker in Rust (REST API, web page, PostgreSQL, team tokens) and the Maven plugin in Java.",
}

# Bullets of the release notes that say nothing to a user of the page.
INTERNAL = ("business", "architecture", "roadmap", "quality", "workflow", "readme",
            "documentation", "documents", "requirements", "planned")


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def key(version):
    return tuple(int(part) for part in version.split("."))


def broker_version(name, manifest, lock):
    """The locked version of a direct dependency that its requirement allows."""
    wanted = manifest["dependencies"][name]
    wanted = wanted if isinstance(wanted, str) else wanted["version"]
    first = wanted.split(".")
    # Before 1.0 the second number is the one that separates incompatible versions.
    prefix = first[:1] if first[0] != "0" else first[:2]
    locked = [package["version"].split("+")[0] for package in lock["package"]
              if package["name"] == name]
    matching = [v for v in locked if v.split(".")[:len(prefix)] == prefix]
    return max(matching, key=lambda v: key(v.split("-")[0]))


def pom_property(name):
    namespace = {"m": "http://maven.apache.org/POM/4.0.0"}
    pom = ElementTree.parse(ROOT / "java/pom.xml").getroot()
    found = pom.find(f"m:properties/m:{name}", namespace)
    if found is None or not found.text:
        sys.exit(f"java/pom.xml has no property {name}")
    return found.text.strip()


def table(rows):
    lines = ['      <div class="scroll">', "        <table>",
             "          <tr><th>Library</th><th>What it is for</th>"
             "<th>Copyright holder</th><th>Licence</th></tr>"]
    for cells in rows:
        escaped = "".join(f"<td>{html.escape(cell, quote=False)}</td>" for cell in cells)
        lines.append(f"          <tr>{escaped}</tr>")
    return lines + ["        </table>", "      </div>"]


def libraries():
    manifest = tomllib.loads(read("Cargo.toml"))
    lock = tomllib.loads(read("Cargo.lock"))
    broker = [(f"{name} {broker_version(name, manifest, lock)}", *words)
              for name, *words in BROKER]
    plugin = [(f"{name} {pom_property(prop)}", *words) for name, prop, *words in PLUGIN]
    return "\n".join(["      <h3>Broker (Rust)</h3>", *table(broker),
                      "      <h3>Maven plugin (Java)</h3>", *table(plugin)])


def releases():
    """Every release snapshot: its version and its notes."""
    found = {}
    for notes in ROOT.glob("releases/*/RELEASE_NOTES.md"):
        found[notes.parent.name.split(" - ")[0]] = notes.read_text(encoding="utf-8")
    if not found:
        sys.exit("there is no release yet: nothing to write")
    return found


def plain_bullet(lines):
    """The first bullet of an entry that a user can read, as HTML."""
    for line in lines:
        if not line.startswith("- "):
            continue
        text = re.sub(r"^(Added|Changed|Fixed|Security|Removed): ", "", line[2:].strip())
        if text.lower().startswith(INTERNAL):
            continue
        text = re.sub(r" \([^()]*(REQ-|ADR-|docs/)[^()]*\)", "", text)
        if len(text) > 240:
            text = text[:240].rsplit(" ", 1)[0] + " ..."
        text = html.escape(text[:1].upper() + text[1:], quote=False)
        return re.sub(r"`([^`]*)`", r"<code>\1</code>", text)
    return "No change visible to users is listed."


def timeline(release):
    found = releases()
    if release not in found:
        sys.exit(f"there is no release {release}")
    entries, released = {}, {}
    for version, notes in found.items():
        date = re.search(r"^Released on (\d{4}-\d{2}-\d{2})", notes, re.MULTILINE)
        if date:
            released[version] = date.group(1)
        for block in re.split(r"^## ", notes, flags=re.MULTILINE)[1:]:
            header = re.match(r"(\d+\.\d+\.\d+) \S+ (\d{4}-\d{2}-\d{2})", block)
            if header and key(header.group(1)) <= key(release):
                entries[header.group(1)] = (header.group(2), block.splitlines()[1:])
    lines = ['      <ol class="timeline">']
    for version in sorted(entries, key=key, reverse=True):
        date, body = entries[version]
        shown = f"released {released[version]}" if version in released else date
        date = released.get(version, date)
        sentence = SENTENCES.get(version) or plain_bullet(body)
        lines.append(f'        <li><h3>{version}</h3><time datetime="{date}">{shown}</time>'
                     f"<p>{sentence}</p></li>")
    return "\n".join(lines + ["      </ol>"])


def replace(page, name, content):
    start, end = f"<!-- generated:{name} -->\n", f"\n      <!-- end:{name} -->"
    before, found, rest = page.partition(start)
    _, closed, after = rest.partition(end)
    if not found or not closed:
        sys.exit(f"the page lacks the markers of the {name} block")
    return before + start + content + end + after


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="change nothing, compare")
    parser.add_argument("--release", help="the release the timeline ends with")
    parser.add_argument("--page", type=Path, default=ROOT / "github_page/index.html")
    arguments = parser.parse_args()
    page = arguments.page.read_text(encoding="utf-8")
    release = arguments.release
    if not release and arguments.check:
        named = re.search(r"/releases/tag/v(\d+\.\d+\.\d+)", page)
        if not named:
            sys.exit("the page names no release")
        release = named.group(1)
    release = release or max(releases(), key=key)
    written = replace(replace(page, "libraries", libraries()), "timeline", timeline(release))
    if not arguments.check:
        arguments.page.write_text(written, encoding="utf-8")
    elif written != page:
        sys.exit("the generated blocks are out of date: run scripts/page-data.py")


if __name__ == "__main__":
    main()
