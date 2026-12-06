#!/usr/bin/env bash
# Measures the broker reads, the map and the plugin analysis against the quality targets, writes
# docs/architecture-measures.md and exits 1 when a target is missed (REQ-114).
# Needs Docker, Rust, a JDK 17+ and Maven.
set -euo pipefail
cd "$(dirname "$0")/.."
log=$(mktemp)
trap 'rm -f "$log"' EXIT
cargo test --quiet --release --test measure -- --ignored --nocapture 2>&1 | tee "$log"
mvn -B -ntp -f java/pom.xml -pl contract-analysis -am test -Dmeasure=true -Djacoco.skip=true \
  -Dtest=AnalysisTimeTest -Dsurefire.failIfNoSpecifiedTests=false 2>&1 | tee -a "$log" |
  grep -E '^MEASURE|ERROR|BUILD' || true

missed=0
today=$(date +%Y-%m-%d)
rows=""
# name, key, target, unit
row() {
  local value verdict
  value=$(awk -v k="$2" '$1=="MEASURE" && $2==k {print $3}' "$log" | tail -n 1)
  [[ -n "$value" ]] || { echo "no value measured for $2" >&2; exit 1; }
  verdict="met"
  if awk -v v="$value" -v t="$3" 'BEGIN {exit !(v >= t)}'; then verdict="MISSED"; missed=1; fi
  rows+="| $1 | under $3 $4 | $value $4 ($verdict) | $today |"$'\n'
}
row "Broker read p95: service list (1,000 services, 10 versions)" read_service_list_p95_ms 200 ms
row "Broker read p95: versions of a service" read_versions_p95_ms 200 ms
row "Broker read p95: one document" read_document_p95_ms 200 ms
row "Map p95 (500 services, 5,000 calls)" map_p95_ms 300 ms
row "Plugin analysis (500 classes)" analysis_500_classes_s 60 s

scripts/measures-doc.sh targets "| Measure | Target | Result | Date |
|---|---|---|---|
${rows}
Machine: $(nproc) processors, $(uname -s) $(uname -m); PostgreSQL 17 in Docker on the same machine; release build."
if [[ $missed -ne 0 ]]; then echo "a quality target is missed" >&2; exit 1; fi
