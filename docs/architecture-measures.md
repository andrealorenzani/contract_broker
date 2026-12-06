# Architecture: measured results

Written by `scripts/measure.sh` (quality targets) and `scripts/concurrency.sh` (concurrent writes). The targets are in [hardening](architecture-hardening.md) and [quality](architecture-quality.md).

## Quality targets

<!-- targets -->
| Measure | Target | Result | Date |
|---|---|---|---|
| Broker read p95: service list (1,000 services, 10 versions) | under 200 ms | 3.3 ms (met) | 2026-12-06 |
| Broker read p95: versions of a service | under 200 ms | 0.6 ms (met) | 2026-12-06 |
| Broker read p95: one document | under 200 ms | 0.3 ms (met) | 2026-12-06 |
| Map p95 (500 services, 5,000 calls) | under 300 ms | 18.3 ms (met) | 2026-12-06 |
| Plugin analysis (500 classes) | under 60 s | 0.8 s (met) | 2026-12-06 |

Machine: 8 processors, Linux x86_64; PostgreSQL 17 in Docker on the same machine; release build.
<!-- end targets -->

## Concurrent writes

<!-- concurrency -->
Each writer registers one service and publishes one document, all at once.

| Engine | Writers | Failed | Retries | Median | p95 | Longest | Date |
|---|---|---|---|---|---|---|---|
| Redis | 50 | 0 | 476 | 44 ms | 77 ms | 86 ms | 2026-12-06 |
| DynamoDB Local | 50 | 0 | 798 | 3635 ms | 4062 ms | 4065 ms | 2026-12-06 |
<!-- end concurrency -->
