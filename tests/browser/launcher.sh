#!/bin/sh
# Starts the broker as a double click does, without a database, and writes what it prints to a
# file: the address holds the token of the set-up page. No browser of this machine is opened.
set -eu
broker=$(realpath "${BROKER_BIN:-../../target/debug/contract_broker}")
folder=$(mktemp -d)
mkdir -p "$(dirname "$2")"
exec env -i PATH=/nonexistent HOME="$folder" \
  CONTRACTBROKER_SETTINGS="$folder/settings.toml" \
  CONTRACTBROKER_LISTEN="127.0.0.1:$1" \
  "$broker" >"$2"
