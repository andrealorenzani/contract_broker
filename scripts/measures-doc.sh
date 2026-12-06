#!/usr/bin/env bash
# Replaces one section of docs/architecture-measures.md, between its two markers.
#   scripts/measures-doc.sh targets|concurrency <text>
set -euo pipefail
cd "$(dirname "$0")/.."
section="${1:?section}"
text="${2:?text}"
file=docs/architecture-measures.md
grep -qF "<!-- $section -->" "$file" || { echo "no section $section in $file" >&2; exit 1; }
new=$(mktemp)
TEXT="$text" awk -v first="<!-- $section -->" -v last="<!-- end $section -->" '
  $0 == first {print; print ENVIRON["TEXT"]; skip = 1; next}
  $0 == last {skip = 0}
  !skip {print}
' "$file" >"$new"
cat "$new" >"$file"
rm -f "$new"
