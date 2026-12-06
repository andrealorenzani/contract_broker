#!/usr/bin/env bash
# Fails when a Java dependency of the report has no accepted licence (REQ-088).
# Usage: licence-check.sh [THIRD-PARTY.txt] [allow-list]
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
report=${1:-$root/java/target/generated-sources/license/THIRD-PARTY.txt}
allowed=${2:-$root/java/licence-allowed.txt}
[[ -f $report && -f $allowed ]] || { echo "licence-check: missing $report or $allowed" >&2; exit 2; }

awk '
  NR == FNR { if ($0 != "" && $0 !~ /^#/) ok[$0] = 1; next }
  /^[[:space:]]+\(/ {
    line = $0
    sub(/^[[:space:]]+/, "", line)
    good = 0
    # One group in parentheses per licence of the dependency: one accepted licence is enough.
    while (substr(line, 1, 1) == "(") {
      end = index(line, ") ")
      if (end == 0) break
      if (substr(line, 2, end - 2) in ok) good = 1
      line = substr(line, end + 2)
    }
    seen++
    if (!good) { print "licence not accepted: " $0; bad++ }
  }
  END {
    if (!seen) { print "licence-check: the report lists no dependency"; exit 2 }
    print "licence-check: " seen " dependencies, " bad + 0 " refused"
    exit bad ? 1 : 0
  }
' "$allowed" "$report"
