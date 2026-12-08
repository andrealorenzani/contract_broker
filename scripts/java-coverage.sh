#!/usr/bin/env bash
# Runs the Java tests (mvn verify on java/pom.xml, with JaCoCo) and prints the line coverage of
# all modules together, with one decimal.
#   scripts/java-coverage.sh                    run and print, e.g. 87.3
#   scripts/java-coverage.sh --fail-under 85    exit 1 if below the threshold
# Reserved to the Principal Engineer and CI. Needs a JDK 17+ and Maven.
# The figure is read from the aggregated report of java/contract-coverage: a class counts when
# the tests of any module run it. Every module with classes must be a dependency of that module.
set -euo pipefail
cd "$(dirname "$0")/.."
min=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --fail-under) min="${2:?usage: --fail-under N}"; shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac; shift
done
log=$(mktemp)
if ! scripts/limited.sh mvn -B -ntp -f java/pom.xml clean verify >"$log" 2>&1; then
  grep -E 'ERROR|FAIL|Tests run:' "$log" | tail -n 60 >&2
  echo "mvn verify failed, full log: $log" >&2
  exit 1
fi
rm -f "$log"
report=java/contract-coverage/target/site/jacoco-aggregate/jacoco.csv
[[ -f $report ]] || { echo "no aggregated JaCoCo report at $report" >&2; exit 1; }
# CSV columns 8 and 9: LINE_MISSED, LINE_COVERED. Truncated, so 84.96 never looks like a pass.
pct=$(awk -F, 'FNR>1 {m+=$8; c+=$9} END {if (m+c==0) exit 1; printf "%.1f", int(1000*c/(m+c))/10}' "$report")
echo "$pct"
if [[ -n "$min" ]] && awk -v p="$pct" -v m="$min" 'BEGIN {exit !(p < m)}'; then
  echo "Java coverage $pct% is below $min%" >&2; exit 1
fi
