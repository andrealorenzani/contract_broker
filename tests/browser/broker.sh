#!/bin/sh
# Starts a broker with the memory store on this machine, in plain HTTP, for the browser checks.
set -eu
broker="${BROKER_BIN:-../../target/debug/contract_broker}"
folder=$(mktemp -d)
export CONTRACTBROKER_SETTINGS="$folder/settings.toml"
unset CONTRACTBROKER_DATABASE_URL
"$broker" config database set --engine memory </dev/null
exec "$broker" serve --listen "127.0.0.1:$1"
