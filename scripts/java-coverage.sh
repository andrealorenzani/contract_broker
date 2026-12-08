#!/usr/bin/env bash
# Runs the Java tests (mvn verify on java/pom.xml, with JaCoCo) and prints the line coverage of
# all modules together, with one decimal.
#   scripts/java-coverage.sh                    run and print, e.g. 87.3
#   scripts/java-coverage.sh --fail-under 85    exit 1 if below the threshold
#   scripts/java-coverage.sh --jdk21            only print the JDK 21 it would use, nothing when
#                                               the default JDK serves (runs no build)
# Reserved to the Principal Engineer and CI. Needs a JDK 17+ and Maven, run as they are.
# The oldest Gradle of the plugin tests does not start on JDK 24 or later. Only there a JDK 21
# is needed besides: CONTRACTBROKER_TEST_JDK21_HOME, or an installed one that this script finds.
# The figure is read from the aggregated report of java/contract-coverage: a class counts when
# the tests of any module run it. Every module with classes must be a dependency of that module.
set -euo pipefail
cd "$(dirname "$0")/.."

is_jdk21() {
  [[ -x $1/bin/java && -x $1/bin/javac ]] && grep -q '^JAVA_VERSION="21[."]' "$1/release" 2>/dev/null
}

# The feature version of the JDK that Maven runs on, e.g. 17; empty when there is no java.
default_jdk() {
  "${JAVA_HOME:+$JAVA_HOME/bin/}java" -XshowSettings:properties -version 2>&1 |
    sed -n 's/^ *java\.specification\.version = \([0-9]*\).*/\1/p'
}

# Prints the home of a JDK 21, or nothing when the default JDK is old enough. A variable that is set is obeyed or refused, never replaced.
jdk21() {
  local default
  default=$(default_jdk) || true
  [[ -n $default ]] || { echo "no java found: check JAVA_HOME and PATH" >&2; return 1; }
  ((default >= 24)) || return 0
  if [[ -n ${CONTRACTBROKER_TEST_JDK21_HOME:-} ]]; then
    if is_jdk21 "$CONTRACTBROKER_TEST_JDK21_HOME"; then
      echo "$CONTRACTBROKER_TEST_JDK21_HOME"; return
    fi
    echo "CONTRACTBROKER_TEST_JDK21_HOME is not the home of a JDK 21: $CONTRACTBROKER_TEST_JDK21_HOME" >&2
    return 1
  fi
  local home
  for home in "${JAVA_HOME_21_X64:-}" "${JAVA_HOME_21_ARM64:-}" \
    "$HOME"/.sdkman/candidates/java/21* /usr/lib/jvm/*21* \
    /Library/Java/JavaVirtualMachines/*21*/Contents/Home; do
    if [[ -n $home ]] && is_jdk21 "$home"; then echo "$home"; return; fi
  done
  echo "no JDK 21 found (the Gradle plugin tests need one on JDK $default): install it or set CONTRACTBROKER_TEST_JDK21_HOME to its home" >&2
  return 1
}

if [[ ${1:-} == --jdk21 ]]; then jdk21; exit; fi
min=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --fail-under) min="${2:?usage: --fail-under N}"; shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac; shift
done
jdk21_home=$(jdk21)
if [[ -n $jdk21_home ]]; then export CONTRACTBROKER_TEST_JDK21_HOME=$jdk21_home; fi
log=$(mktemp)
if ! scripts/limited.sh mvn -B -ntp -T 1C -f java/pom.xml clean verify >"$log" 2>&1; then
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
