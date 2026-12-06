#!/usr/bin/env bash
# Runs the example producer and consumer against a broker started here, with the plugin built
# from this repository, and fails when the consumer does not see the producer's contract
# (REQ-113). Everything is written to a new temporary folder; Maven reads the artefacts already
# downloaded from the local repository. Needs Rust, a JDK 17+, Maven 3.9+ and curl.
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
url="http://127.0.0.1:$port"
if curl -s -o /dev/null "$url/health"; then echo "port $port is in use: set EXAMPLE_PORT" >&2; exit 1; fi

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

export CONTRACTBROKER_SETTINGS="$work/settings.toml"
export CONTRACTBROKER_DATABASE_URL="sqlite://$work/broker.db"
# HTTPS is the main listener and needs a pair; the example POMs reach the broker over plain
# HTTP on 127.0.0.1, which is accepted for that address only.
"$executable" certificate >/dev/null
"$executable" serve --listen "127.0.0.1:$((port + 1))" --http-listen "127.0.0.1:$port" \
  >"$work/broker.log" 2>&1 &
broker=$!
for _ in $(seq 1 100); do
  curl -sf -o /dev/null "$url/health" && break
  kill -0 "$broker" 2>/dev/null || { tail -n 20 "$work/broker.log" >&2; exit 1; }
  sleep 0.2
done
"$executable" admin team add demo >/dev/null
CONTRACTBROKER_TOKEN=$("$executable" admin token issue demo | tail -n 1)
export CONTRACTBROKER_TOKEN

for project in producer consumer; do
  mkdir -p "$work/$project"
  cp "example/$project/pom.xml" "$work/$project/"
  cp -r "example/$project/src" "$work/$project/"
  sed -i "s#http://127.0.0.1:8080#$url#" "$work/$project/pom.xml"
  run "$project" "${maven[@]}" -f "$work/$project/pom.xml" package -Dcontractbroker.branch=main
done

consumers=$(curl -sf "$url/api/v1/services/example-producer/consumers?environment=test")
if [[ "$consumers" != *example-consumer* ]]; then
  echo "the consumer is not listed for the producer: $consumers" >&2
  exit 1
fi
# A call checked against the producer's published endpoints passes; one without a definition
# would be a warning or a failure.
if ! grep -E "Contract verification: [1-9][0-9]* passed, 0 warning\(s\), 0 failure\(s\)" \
  "$work/consumer.log"; then
  echo "the consumer's build did not check the producer's contract" >&2
  grep -E "contract|WARN" "$work/consumer.log" | tail -n 20 >&2
  exit 1
fi
echo "example run passed: the consumer saw the producer's contract"
