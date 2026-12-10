#!/usr/bin/env bash
# The static checks of the Dart code: licences and headers, the lock files, the versions, format,
# analysis, and a dry run of the publication to pub.dev (nothing is ever published).
#   scripts/dart-check.sh
set -euo pipefail
cd "$(dirname "$0")/.."
[[ -n ${MEMORY_LIMITED:-} || ${CI:-} == true ]] || exec scripts/limited.sh "$0" "$@"
source scripts/dart-sdk.sh
dart() { command "$dart" --suppress-analytics "$@"; }

published=(dart/contract_broker_annotations dart/contract_broker_flutter)
projects=("${published[@]}" example/flutter-app)
# The projects whose lock file is committed.
locked=(dart/contract_broker_flutter example/flutter-app)

fail() { echo "dart-check: $*" >&2; exit 1; }

for project in dart/contract_broker_flutter example/flutter-app; do
  cmp -s LICENSE "$project/LICENSE" || fail "$project/LICENSE is not a copy of LICENSE"
done
grep -q '^BSD 3-Clause License' dart/contract_broker_annotations/LICENSE &&
  grep -q 'Andrea Lorenzani' dart/contract_broker_annotations/LICENSE ||
  fail "dart/contract_broker_annotations/LICENSE is not the BSD-3-Clause text"

while IFS= read -r file; do
  licence=GPL-3.0-only
  [[ $file == dart/contract_broker_annotations/* ]] && licence=BSD-3-Clause
  [[ $(sed -n 1p "$file") == "// SPDX-License-Identifier: $licence" ]] &&
    sed -n 2p "$file" | grep -qE '^// Copyright \(C\) [0-9]{4} Andrea Lorenzani$' ||
    fail "$file does not start with the $licence header"
done < <(find "${projects[@]}" -name '*.dart' -not -path '*/.dart_tool/*')

version=$(scripts/version.sh get)
for project in "${projects[@]}"; do
  found=$(sed -n 's/^version: *\([^+ ]*\).*/\1/p' "$project/pubspec.yaml")
  [[ $found == "$version" ]] || fail "$project/pubspec.yaml has version $found, not $version"
done
for project in "${locked[@]}"; do
  [[ -f $project/pubspec.lock ]] || fail "$project/pubspec.lock is missing"
  ! git check-ignore -q "$project/pubspec.lock" || fail "$project/pubspec.lock is ignored by git"
done

for project in "${projects[@]}"; do
  echo "== $project"
  lock=()
  [[ " ${locked[*]} " != *" $project "* ]] || lock=(--enforce-lockfile)
  (cd "$project" && dart pub get "${lock[@]}" >/dev/null)
  (cd "$project" && dart format --output=none --set-exit-if-changed .)
  (cd "$project" && dart analyze --fatal-infos)
done

# From a copy outside the repository: pub warns about files that are not committed yet.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for project in "${published[@]}"; do
  echo "== publish dry run: $project"
  copy="$work/$(basename "$project")"
  mkdir "$copy"
  tar -C "$project" --exclude=.dart_tool --exclude=coverage -cf - . | tar -C "$copy" -xf -
  (cd "$copy" && dart pub publish --dry-run)
done
echo "dart-check: ok"
