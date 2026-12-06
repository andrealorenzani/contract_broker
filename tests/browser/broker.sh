#!/bin/sh
# Starts a broker with the memory store on this machine for the browser checks: HTTPS on the port
# after the next one (with a pair made by `contract_broker certificate`) and plain HTTP on
# 127.0.0.1:<port>, which the Firefox run uses (the Secure cookie is checked over loopback).
set -eu
broker="${BROKER_BIN:-../../target/debug/contract_broker}"
folder=$(mktemp -d)
export CONTRACTBROKER_SETTINGS="$folder/settings.toml"
unset CONTRACTBROKER_DATABASE_URL
"$broker" config database set --engine memory </dev/null
"$broker" certificate >/dev/null
exec "$broker" serve --listen "127.0.0.1:$(($1 + 2))" --http-listen "127.0.0.1:$1"
