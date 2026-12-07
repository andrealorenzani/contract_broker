# Architecture: container image (0.1.0)

Business rules: [broker, REQ-041 and REQ-042](business-broker.md); the transport rules REQ-043 and REQ-044 are in [transport](architecture-transport.md).

## Build

- `Dockerfile` at the repository root, two stages.
- Build stage: `rust:1-bookworm` (latest stable Rust, Debian bookworm so the glibc matches the runtime). It runs `cargo build --release --locked --bin contract_broker` on the copied sources: `Cargo.toml`, `Cargo.lock`, `build.rs`, `src/`, `migrations/` (embedded at compile time), `templates/` and `static/` (compiled in).
- Runtime stage: `gcr.io/distroless/cc-debian12:nonroot`: no shell, no package manager, runs as a non-root user (UID 65532); it provides the C runtime that the Rust binary needs.
- `.dockerignore` is a whitelist: only the files above reach the build. The Java part, the docs, the releases, `target/` and any certificate or key file never enter the image.
- The image starts `contract_broker serve` (`ENTRYPOINT` and `CMD`) with `CONTRACTBROKER_LISTEN=0.0.0.0:8443`, `CONTRACTBROKER_TLS_CERT=/run/contract-broker/tls/tls.crt` and `CONTRACTBROKER_TLS_KEY=/run/contract-broker/tls/tls.key` (set with `ENV`), and exposes port 8443.

## Certificate and key

- The image holds no certificate and no key. The operator mounts a directory that contains `tls.crt` (certificate chain, leaf first) and `tls.key` (private key) at `/run/contract-broker/tls`, read-only.
- The key must be readable by UID 65532 and by no other account: for example `chown 65532 tls.key` and `chmod 0400 tls.key` on the host. The broker refuses a key readable by group or others (ADR-061).
- Without the mounted files, or with a wrong mount, the container stops at start-up with a message that names the missing file. From 0.6.1 the container has no plain HTTP: with the two TLS variables empty it stops at start-up (REQ-041, REQ-147; ADR-179 removes the 0.4.0 departure, ADR-119). It never generates a certificate (REQ-044).
- Example (Docker run): `docker run -v ./tls:/run/contract-broker/tls:ro -e CONTRACTBROKER_DATABASE_URL=... ghcr.io/andrealorenzani/contract_broker:0.1.0`. The image exposes 8443; map it to the host port the network needs.
- Renewal: replace the two files and restart the container.

## Settings and secrets

- All other settings come from environment variables at run time (database URL, pool size, and so on). The image holds no credential, no database address and no token (REQ-041).
- The container serves HTTPS on port 8443 only, and only once it has the certificate and key; it has no plain listener (0.6.1, ADR-179).

## Publication

- Workflow job `container` in `.github/workflows/build.yml`, run only for tags `v*`, after the check job.
- Registry: GitHub Container Registry, `ghcr.io/andrealorenzani/contract_broker`. Login with the repository token; only that job has `packages: write`.
- Tags: the version number (`0.1.0`) and `latest`, which moves to each new `v*` tag (the newest pushed release).
- Platform: `linux/amd64` in 0.1.0; other platforms are future work.
- Assumption to verify at the first push: a new package may be private by default; the owner sets it public once in the package settings.

## Decisions

- **Distroless runtime** (ADR-054): no shell or package manager to exploit, small. Alternatives: `debian:bookworm-slim` (shell and packages, larger); `scratch` with a static musl build (smallest, but a second build target to maintain).
- **Certificate mounted, never baked in** (ADR-061): a certificate in the image would be public and fixed at build time; the operator's own certificate is mounted at run time.
- **Port 8443 with HTTPS** (ADR-054, ADR-059, ADR-179): the container is reachable over a network with TLS only; with empty TLS variables it stops at start-up (0.6.1; the 0.4.0 plain option, ADR-119, is removed).
- **Latest stable Rust in the build stage**, not the crate's MSRV, as the project rule requires.
- **Tags by version, `latest` on tags** (ADR-055). Alternatives: Docker Hub (needs another account, refused by the business); publishing on every push to `main` (cluttered registry).

## Known limitations

- Base images are pinned by tag, not by digest, in 0.1.0 (future: digest pinning).
- One platform only (`linux/amd64`).
- Docker Desktop bind mounts may show other owners or modes for the key file; the key check may then refuse a valid key. The operator fixes the owner and mode.
- No health check in the image (the distroless runtime has no tool to run one); the container's health is checked from outside.
