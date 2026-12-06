#!/usr/bin/env bash
# Measures simultaneous writes against Redis and DynamoDB Local and writes the retry count and
# the response times to docs/architecture-measures.md (REQ-115). No threshold. Needs Docker.
set -euo pipefail
cd "$(dirname "$0")/.."
log=$(mktemp)
trap 'rm -f "$log"' EXIT
cargo test --quiet --release --test concurrency -- --ignored --nocapture 2>&1 | tee "$log"
rows=$(sed -n 's/^.*MEASURE \({.*}\)$/\1/p' "$log" | python3 -I -c '
import json, sys, datetime
today = datetime.date.today().isoformat()
for line in sys.stdin:
    m = json.loads(line)
    print("| {engine} | {writers} | {failed} | {retries} | {median_ms} ms | {p95_ms} ms | {max_ms} ms | {today} |".format(today=today, **m))
')
[[ -n "$rows" ]] || { echo "nothing was measured" >&2; exit 1; }
scripts/measures-doc.sh concurrency "Each writer registers one service and publishes one document, all at once.

| Engine | Writers | Failed | Retries | Median | p95 | Longest | Date |
|---|---|---|---|---|---|---|---|
$rows"
