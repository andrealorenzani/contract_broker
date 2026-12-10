#!/usr/bin/env bash
# Runs the Dart tests (the two packages and the example) and gives the line coverage of lib/ of the
# two packages together.
#   scripts/dart-coverage.sh [--fail-under N]
set -euo pipefail
cd "$(dirname "$0")/.."
[[ -n ${MEMORY_LIMITED:-} || ${CI:-} == true ]] || exec scripts/limited.sh "$0" "$@"
source scripts/dart-sdk.sh

under=0
if [[ ${1:-} == --fail-under ]]; then under=${2:?usage: --fail-under N}; fi

reports=()
for package in dart/contract_broker_annotations dart/contract_broker_flutter; do
  echo "== $package"
  rm -rf "$package/coverage"
  (cd "$package" && "$dart" --suppress-analytics pub get >/dev/null &&
    "$dart" --suppress-analytics test --coverage-path=coverage/lcov.info)
  reports+=("$package/coverage/lcov.info")
done
echo "== example/flutter-app"
(cd example/flutter-app && "$dart" --suppress-analytics pub get >/dev/null &&
  "$dart" --suppress-analytics test)

awk -F: -v under="$under" '
  /^SF:/ { counted = $0 ~ /\/lib\// }
  counted && /^LF:/ { found += $2 }
  counted && /^LH:/ { hit += $2 }
  END {
    if (found == 0) { print "dart-coverage: no lines measured" > "/dev/stderr"; exit 1 }
    percent = 100 * hit / found
    printf "Dart line coverage: %.1f%% (%d/%d lines)\n", percent, hit, found
    if (percent < under) { printf "below %s%%\n", under > "/dev/stderr"; exit 1 }
  }' "${reports[@]}"
