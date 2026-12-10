#!/usr/bin/env bash
# Single place to read, compute and change the project version everywhere.
#   scripts/version.sh get            current version (Cargo.toml)
#   scripts/version.sh next-patch     current with last number +1   (0.1.2 -> 0.1.3)
#   scripts/version.sh next-major     next major release            (0.1.2 -> 1.0.0)
#   scripts/version.sh set X.Y.Z      write X.Y.Z everywhere, then check
#   scripts/version.sh check          fail if any location disagrees
#   scripts/version.sh published X.Y.Z  write X.Y.Z, a version published on Maven Central,
#                                       in the README Maven and Gradle snippets
# Locations: Cargo.toml [package] version, Cargo.lock, README.md version badge,
# every pom.xml under java/ and example/ (project and own <parent> version; test fixtures are
# left out), the pubspec.yaml of the Dart packages and of example/flutter-app (the build number
# after "+" is kept), the CHANGELOG.md of the Dart packages (an entry for the version), and the
# dependency lines "contract_broker_...: ^X.Y.Z" of README.md and of the Dart package READMEs.
# The README Maven snippets of our own groupId and the README Gradle plugin snippet
# (id 'name.andrealorenzani.contractbroker' version 'X') are not the project version: they show the
# latest version published on Maven Central, so "set" leaves them alone and "check" only requires
# that they agree with each other.
set -euo pipefail
cd "$(dirname "$0")/.."

name=$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -1)
get() { sed -n '/^\[package\]/,/^\[/ s/^version = "\(.*\)"/\1/p' Cargo.toml | head -1; }
lock_version() { awk -v n="$1" '$0=="name = \""n"\"" {getline; gsub(/version = |"/,""); print; exit}' Cargo.lock; }
readme_version() { sed -n 's/.*badge\/version-\([0-9][0-9.]*\)-.*/\1/p' README.md | head -1; }
gradle_readme_version() { sed -n "s/.*id 'name\.andrealorenzani\.contractbroker' version '\([0-9][0-9.]*\)'.*/\1/p" README.md | head -1; }

poms() {
  local d; for d in java example; do
    [[ ! -d $d ]] || find "$d" -name pom.xml -not -path '*/target/*' -not -path '*/src/test/*'
  done | sort
}
pubspecs() { ls dart/*/pubspec.yaml example/flutter-app/pubspec.yaml 2>/dev/null || true; }
dart_changelogs() { ls dart/*/CHANGELOG.md 2>/dev/null || true; }
dart_readmes() { ls README.md dart/*/README.md 2>/dev/null || true; }
dart_snippet='^\( *contract_broker_\(annotations\|flutter\): *\^\)'
dart_versions_set() {
  local v=$1 f
  for f in $(pubspecs); do sed -i "s/^version: *[0-9][0-9.]*/version: $v/" "$f"; done
  for f in $(dart_changelogs); do
    [[ $(sed -n 's/^## *//p' "$f" | head -1) == "$v" ]] ||
      sed -i "1i ## $v\n\n- See the changelog of contract_broker.\n" "$f"
  done
  for f in $(dart_readmes); do sed -i "s/$dart_snippet[0-9][0-9.]*/\1$v/" "$f"; done
}
dart_versions_check() {
  local v=$1 f found bad=0
  for f in $(pubspecs); do
    found=$(sed -n 's/^version: *\([^+ ]*\).*/\1/p' "$f")
    [[ $found == "$v" ]] || { echo "version mismatch: $f has $found" >&2; bad=1; }
  done
  for f in $(dart_changelogs); do
    found=$(sed -n 's/^## *//p' "$f" | head -1)
    [[ $found == "$v" ]] || { echo "version mismatch: $f starts with $found" >&2; bad=1; }
  done
  for f in $(dart_readmes); do
    for found in $(sed -n "s/$dart_snippet\([0-9][0-9.]*\).*/\3/p" "$f"); do
      [[ $found == "$v" ]] || { echo "version mismatch: $f asks for $found" >&2; bad=1; }
    done
  done
  return $bad
}
# pom_versions set|check version: the POM locations (see scripts/pom-version.py).
pom_versions() { local mode=$1 v=$2; local -a files=(); mapfile -t files < <(poms); python3 -I scripts/pom-version.py "$mode" "$v" "${files[@]}"; }
set_published() {
  sed -i "s/\(id 'name\.andrealorenzani\.contractbroker' version '\)[0-9][0-9.]*'/\1$1'/" README.md
  python3 -I scripts/pom-version.py set "$1" README.md
}

check() {
  local c l r g; c=$(get); l=$(lock_version "$name"); r=$(readme_version); g=$(gradle_readme_version)
  pom_versions check "$c" || return 1
  dart_versions_check "$c" || return 1
  python3 -I scripts/pom-version.py check "$g" README.md || return 1
  if [[ "$c" == "$l" && "$c" == "$r" ]]; then echo "version $c consistent (README snippets: $g on Maven Central)"; return 0; fi
  echo "version mismatch: Cargo.toml=$c Cargo.lock=$l README badge=$r" >&2; return 1
}

case "${1:-}" in
  get) get ;;
  next-patch) IFS=. read -r a b c <<<"$(get)"; echo "$a.$b.$((c + 1))" ;;
  next-major) IFS=. read -r a _ _ <<<"$(get)"; echo "$((a + 1)).0.0" ;;
  set)
    v="${2:?usage: set X.Y.Z}"
    [[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "invalid version: $v" >&2; exit 1; }
    # All-or-nothing: back up every location, restore them all if any step fails.
    backup=$(mktemp -d)
    cp Cargo.toml Cargo.lock README.md "$backup/"
    mapfile -t pomfiles < <(poms)
    [[ ${#pomfiles[@]} -eq 0 ]] || cp --parents "${pomfiles[@]}" "$backup/"
    mapfile -t dartfiles < <(pubspecs; dart_changelogs; dart_readmes | grep -v '^README.md$' || true)
    [[ ${#dartfiles[@]} -eq 0 ]] || cp --parents "${dartfiles[@]}" "$backup/"
    restore() { cp -r "$backup/." .; rm -rf "$backup"; echo "version.sh: failed, nothing changed" >&2; }
    trap 'restore; exit 1' ERR
    sed -i "/^\[package\]/,/^\[/ s/^version = \".*\"/version = \"$v\"/" Cargo.toml
    sed -i "s/badge\/version-[0-9][0-9.]*-/badge\/version-$v-/" README.md
    pom_versions set "$v"
    dart_versions_set "$v"
    # Rewrite only the entries of our package in Cargo.lock: no build, no system libraries needed.
    cargo update --workspace --offline -q 2>/dev/null || cargo update --workspace -q
    check
    trap - ERR
    rm -rf "$backup" ;;
  published)
    v="${2:?usage: published X.Y.Z}"
    [[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "invalid version: $v" >&2; exit 1; }
    set_published "$v"
    check ;;
  check) check ;;
  *) sed -n '2,10p' "$0"; exit 1 ;;
esac
