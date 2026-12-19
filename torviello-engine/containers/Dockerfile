# Copyright (c) 2026 Torviello.
# syntax=docker/dockerfile:1
ARG RUST_IMAGE=rust:1.96-bookworm
ARG RUNTIME_IMAGE=debian:bookworm-slim
FROM ${RUST_IMAGE} AS build
ARG CARGO_FEATURES=engine
# .cargo/config.toml links the Linux targets with clang, which the rust image lacks.
RUN apt-get update \
    && apt-get install -y --no-install-recommends clang \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY LICENSE ./LICENSE
COPY torviello-engine/Cargo.toml torviello-engine/Cargo.lock ./torviello-engine/
COPY torviello-engine/.cargo ./torviello-engine/.cargo
COPY torviello-engine/services/engine ./torviello-engine/services/engine
COPY torviello-engine/crates ./torviello-engine/crates
# build.rs compiles contracts/proto, the docs embed contracts/openapi.yaml, and the
# server reads config/model-registry.toml relative to the crate.
COPY torviello-engine/contracts ./torviello-engine/contracts
COPY torviello-engine/config ./torviello-engine/config
WORKDIR /src/torviello-engine
RUN cargo build --release --locked --no-default-features --features "${CARGO_FEATURES}"

FROM ${RUNTIME_IMAGE}
ARG CARGO_FEATURES=engine
LABEL org.opencontainers.image.title="torviello-engine" \
      org.opencontainers.image.description="Torviello inference engine (${CARGO_FEATURES} profile)" \
      org.opencontainers.image.licenses="LicenseRef-Torviello-Source-Available-1.0"
RUN groupadd --system torviello \
    && useradd --system --gid torviello --home-dir /opt/torviello --shell /usr/sbin/nologin torviello
WORKDIR /opt/torviello
COPY --from=build /src/torviello-engine/target/release/torviello-engine /usr/local/bin/torviello-engine
COPY torviello-engine/config ./config
COPY torviello-engine/services/engine/api/contracts/schema.json ./torviello-engine/services/engine/api/contracts/schema.json
COPY LICENSE NOTICE COMMERCIAL_LICENSE.md /usr/share/doc/torviello/
COPY torviello-engine/services/engine/assets/scalar.LICENSE.txt /usr/share/doc/torviello/scalar.LICENSE.txt
COPY torviello-docs/docs/INSTALL.md torviello-docs/docs/DEPLOYMENT.md torviello-docs/docs/SUPPORTED_PLATFORMS.md ./docs/
RUN mkdir -p /var/lib/torviello && chown -R torviello:torviello /opt/torviello /var/lib/torviello
USER torviello
ENV TORCH_CONFIG=/opt/torviello/config/default.toml \
    TORCH_HOST=127.0.0.1 \
    TORCH_PORT=8000 \
    TORCH_DATABASE_URL=sqlite:///var/lib/torviello/engine.db
EXPOSE 8000
ENTRYPOINT ["/usr/local/bin/torviello-engine"]
