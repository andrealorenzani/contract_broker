#!/usr/bin/env python3
"""Used by scripts/version.sh: set or check the project version in POMs and README snippets.

usage: pom-version.py set|check VERSION README [POM...]
In a POM: the <version> of <project> and of a <parent> with our groupId.
In the README: a <version> following our <groupId> and an <artifactId>.
"""
import pathlib
import re
import sys

GROUP = "name.andrealorenzani.contractbroker"
TOKEN = re.compile(r"<!--.*?-->|<\?.*?\?>|<(/?)([\w.:-]+)[^>]*?(/?)>", re.S)
SNIPPET = re.compile(
    r"(<groupId>" + re.escape(GROUP) + r"</groupId>\s*<artifactId>[^<]+</artifactId>\s*<version>)([^<]+)(</version>)"
)


def pom_spans(text):
    """Spans of the version texts that must equal the project version."""
    stack, opened, spans, parent = [], [], [], {}
    for m in TOKEN.finditer(text):
        closing, tag, empty = m.group(1), m.group(2), m.group(3)
        if tag is None or empty:
            continue
        if not closing:
            stack.append(tag)
            opened.append(m.end())
            continue
        path, start = "/".join(stack), opened.pop()
        stack.pop()
        if path == "project/version":
            spans.append((start, m.start()))
        elif path == "project/parent/groupId":
            parent["group"] = text[start:m.start()].strip()
        elif path == "project/parent/version":
            parent["span"] = (start, m.start())
    if parent.get("group") == GROUP and "span" in parent:
        spans.append(parent["span"])
    return sorted(spans)


def main():
    mode, version, readme, *poms = sys.argv[1:]
    bad = []
    for name in [readme, *poms]:
        path = pathlib.Path(name)
        text = path.read_text(encoding="utf-8")
        if name == readme:
            spans = [m.span(2) for m in SNIPPET.finditer(text)]
        else:
            spans = pom_spans(text)
            if not spans:
                bad.append(f"{name}: no project version found")
        for start, end in reversed(spans):
            if mode == "set":
                text = text[:start] + version + text[end:]
            elif text[start:end].strip() != version:
                bad.append(f"{name}={text[start:end].strip()}")
        if mode == "set":
            path.write_text(text, encoding="utf-8")
    if bad:
        print(f"version mismatch (expected {version}): " + ", ".join(bad), file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
