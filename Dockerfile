# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Andrea Lorenzani
#
# The broker as a container image. It holds no certificate, no key and no credential: mount a
# directory with tls.crt and tls.key at /run/contract-broker/tls (the key readable by user 65532
# only) and set CONTRACTBROKER_DATABASE_URL when the container runs.

FROM rust:1-bookworm AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY migrations ./migrations
COPY templates ./templates
COPY static ./static
RUN cargo build --release --locked --bin contract_broker

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /build/target/release/contract_broker /usr/local/bin/contract_broker
ENV CONTRACTBROKER_LISTEN=0.0.0.0:8443 \
    CONTRACTBROKER_TLS_CERT=/run/contract-broker/tls/tls.crt \
    CONTRACTBROKER_TLS_KEY=/run/contract-broker/tls/tls.key
EXPOSE 8443
USER nonroot:nonroot
ENTRYPOINT ["/usr/local/bin/contract_broker"]
CMD ["serve"]
