#!/usr/bin/env bash
# Feature coverage must be 100%: every implemented requirement has at least one test.
# Requirements: lines in docs/business.md or its sub-documents docs/business-*.md like "- REQ-001 (implemented): ...".
# Tests declare what they cover with a comment "// covers: REQ-001" in src/, tests/, java/**/src/test/,
# dart/*/test/ or example/flutter-app/test/.
set -euo pipefail
cd "$(dirname "$0")/.."
mapfile -t reqs < <(grep -ohE 'REQ-[0-9]+ \(implemented\)' docs/business.md docs/business-*.md 2>/dev/null | cut -d' ' -f1 | sort -u || true)
missing=()
testdirs=(src tests)
if [[ -d java ]]; then mapfile -t -O 2 testdirs < <(find java -type d -path '*/src/test' -not -path '*/target/*'); fi
for d in dart/*/test example/flutter-app/test; do [[ ! -d $d ]] || testdirs+=("$d"); done
for r in "${reqs[@]}"; do
  grep -rqE "covers:.*\b$r\b" "${testdirs[@]}" 2>/dev/null || missing+=("$r")
done
total=${#reqs[@]}; ok=$((total - ${#missing[@]}))
echo "feature coverage: $ok/$total implemented requirements have tests"
if [[ ${#missing[@]} -gt 0 ]]; then echo "missing tests for: ${missing[*]}" >&2; exit 1; fi
