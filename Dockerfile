# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Andrea Lorenzani
#
# The broker as a container image. It holds no certificate, no key and no credential: mount a
# directory with tls.crt and tls.key at /run/contract-broker/tls (the key readable by user 65532
# only) and set CONTRACTBROKER_DATABASE_URL when the container runs. The broker serves HTTPS only:
# without the mounted files it stops, and the image has no plain HTTP setting.

# Both base images are pinned by digest (read on 2026-12-06 with `docker buildx imagetools
# inspect`): the tag is for people, and the digest changes only on purpose.
FROM rust:1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY migrations ./migrations
COPY templates ./templates
COPY static ./static
# The splash screen: its picture, and the changes it lists (the changelog, or the release notes).
COPY assets/images/splash_screen.png ./assets/images/splash_screen.png
COPY docs/changelog.md ./docs/changelog.md
COPY releases ./releases
RUN cargo build --release --locked --bin contract_broker

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
COPY --from=build /build/target/release/contract_broker /usr/local/bin/contract_broker
ENV CONTRACTBROKER_LISTEN=0.0.0.0:8443 \
    CONTRACTBROKER_TLS_CERT=/run/contract-broker/tls/tls.crt \
    CONTRACTBROKER_TLS_KEY=/run/contract-broker/tls/tls.key
EXPOSE 8443
USER nonroot:nonroot
HEALTHCHECK CMD ["/usr/local/bin/contract_broker", "health"]
ENTRYPOINT ["/usr/local/bin/contract_broker"]
CMD ["serve"]
