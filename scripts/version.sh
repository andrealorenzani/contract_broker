#!/usr/bin/env bash
# Single place to read, compute and change the project version everywhere.
#   scripts/version.sh get            current version (Cargo.toml)
#   scripts/version.sh next-patch     current with last number +1   (0.1.2 -> 0.1.3)
#   scripts/version.sh next-major     next major release            (0.1.2 -> 1.0.0)
#   scripts/version.sh set X.Y.Z      write X.Y.Z everywhere, then check
#   scripts/version.sh check          fail if any location disagrees
# Locations: Cargo.toml [package] version, Cargo.lock, README.md version badge,
# every pom.xml under java/ and example/ (project and own <parent> version; test fixtures are
# left out), README.md Maven snippets of our own groupId and the README Gradle plugin snippet
# (id 'name.andrealorenzani.contractbroker' version 'X').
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
# pom_versions get|set [version]: the POM and README locations (see scripts/pom-version.py).
pom_versions() { local mode=$1 v=$2; local -a files=(); mapfile -t files < <(poms); python3 -I scripts/pom-version.py "$mode" "$v" README.md "${files[@]}"; }

check() {
  local c l r g; c=$(get); l=$(lock_version "$name"); r=$(readme_version); g=$(gradle_readme_version)
  pom_versions check "$c" || return 1
  if [[ "$c" == "$l" && "$c" == "$r" && "$c" == "$g" ]]; then echo "version $c consistent"; return 0; fi
  echo "version mismatch: Cargo.toml=$c Cargo.lock=$l README badge=$r README Gradle=$g" >&2; return 1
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
    restore() { cp -r "$backup/." .; rm -rf "$backup"; echo "version.sh: failed, nothing changed" >&2; }
    trap 'restore; exit 1' ERR
    sed -i "/^\[package\]/,/^\[/ s/^version = \".*\"/version = \"$v\"/" Cargo.toml
    sed -i "s/badge\/version-[0-9][0-9.]*-/badge\/version-$v-/" README.md
    sed -i "s/\(id 'name\.andrealorenzani\.contractbroker' version '\)[0-9][0-9.]*'/\1$v'/" README.md
    pom_versions set "$v"
    # Rewrite only the entries of our package in Cargo.lock: no build, no system libraries needed.
    cargo update --workspace --offline -q 2>/dev/null || cargo update --workspace -q
    check
    trap - ERR
    rm -rf "$backup" ;;
  check) check ;;
  *) sed -n '2,10p' "$0"; exit 1 ;;
esac
