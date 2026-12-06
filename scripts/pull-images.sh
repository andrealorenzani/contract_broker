#!/usr/bin/env bash
# Pulls the database images of the tests before they run, three attempts each (REQ-107).
set -euo pipefail
pause="${PULL_PAUSE_SECONDS:-10}"
for image in postgres:17-alpine mysql:9.7 redis:8-alpine amazon/dynamodb-local:latest cassandra:5.0; do
  for attempt in 1 2 3; do
    if docker pull --quiet "$image"; then break; fi
    if [[ $attempt -eq 3 ]]; then echo "$image could not be pulled" >&2; exit 1; fi
    sleep "$pause"
  done
done
