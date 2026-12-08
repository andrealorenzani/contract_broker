#!/usr/bin/env bash
# Runs the example producer and consumer against a broker started here, with the plugin built
# from this repository, and fails when the consumer does not see the producer's contract
# (REQ-113), then publishes the Camel pair too. The broker is reached over HTTPS, as the examples
# are written to do (REQ-176). Everything is written to a new temporary folder; Maven reads the
# artefacts already downloaded from the local repository. Needs Rust, a JDK 17+, Maven 3.9+ and curl.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
work=$(mktemp -d)
broker=""
stop() {
  if [[ -n "$broker" ]]; then kill "$broker" 2>/dev/null || true; wait "$broker" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap stop EXIT

port="${EXAMPLE_PORT:-18090}"
url="https://127.0.0.1:$port"
if curl -sk -o /dev/null "$url/health"; then echo "port $port is in use: set EXAMPLE_PORT" >&2; exit 1; fi

run() {
  local log="$work/$1.log"
  shift
  if ! "$@" >"$log" 2>&1; then
    tail -n 60 "$log" >&2
    exit 1
  fi
}
maven=(mvn -B -ntp "-Dmaven.repo.local=$work/repository"
  "-Dmaven.repo.local.tail=${MAVEN_CACHE:-$HOME/.m2/repository}")

run broker-build cargo build --locked
executable="$root/target/debug/contract_broker"
run plugin-build "${maven[@]}" -f java/pom.xml install -DskipTests

# Nothing of a broker already set up on this machine is used.
unset CONTRACTBROKER_LISTEN CONTRACTBROKER_HTTP_LISTEN CONTRACTBROKER_TLS_CERT CONTRACTBROKER_TLS_KEY
export CONTRACTBROKER_SETTINGS="$work/settings.toml"
export CONTRACTBROKER_DATABASE_URL="sqlite://$work/broker.db"
# The pair and the authority go to the tls folder next to the settings, where the broker finds
# them; the builds trust the authority through the variable the plugin reads.
"$executable" certificate >/dev/null
export CONTRACTBROKER_CA_CERTIFICATE="$work/tls/ca.crt"
curl=(curl --cacert "$CONTRACTBROKER_CA_CERTIFICATE")
"$executable" serve --listen "127.0.0.1:$port" >"$work/broker.log" 2>&1 &
broker=$!
for _ in $(seq 1 100); do
  "${curl[@]}" -sf -o /dev/null "$url/health" && break
  kill -0 "$broker" 2>/dev/null || { tail -n 20 "$work/broker.log" >&2; exit 1; }
  sleep 0.2
done
"$executable" admin team add demo >/dev/null
CONTRACTBROKER_TOKEN=$("$executable" admin token issue demo | tail -n 1)
export CONTRACTBROKER_TOKEN

# Builds a copy of one example; only the port of the broker differs from what its POM says.
build() {
  mkdir -p "$work/$1"
  cp "example/$1/pom.xml" "$work/$1/"
  cp -r "example/$1/src" "$work/$1/"
  run "$1" "${maven[@]}" -f "$work/$1/pom.xml" package -Dcontractbroker.branch=main \
    "-Dcontractbroker.url=$url"
}
for project in producer consumer; do
  build "$project"
done

consumers=$("${curl[@]}" -sf "$url/api/v1/services/example-producer/consumers?environment=test")
if [[ "$consumers" != *example-consumer* ]]; then
  echo "the consumer is not listed for the producer: $consumers" >&2
  exit 1
fi
# A call checked against the producer's published endpoints passes; one without a definition
# would be a warning or a failure.
checked() {
  if ! grep -E "Contract verification: [1-9][0-9]* passed, 0 warning\(s\), 0 failure\(s\)" \
    "$work/$1.log"; then
    echo "the build of $1 did not check its producer's contract" >&2
    grep -E "contract|WARN" "$work/$1.log" | tail -n 20 >&2
    exit 1
  fi
}
checked consumer
for project in camel-producer camel-consumer; do
  build "$project"
done
checked camel-consumer
echo "example run passed: each consumer saw its producer's contract, over HTTPS"
