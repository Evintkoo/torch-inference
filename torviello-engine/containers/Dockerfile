# Copyright (c) 2026 Torviello.
# syntax=docker/dockerfile:1
# trixie: the prebuilt ONNX Runtime needs a newer libstdc++ than bookworm has.
ARG RUST_IMAGE=rust:1.96-trixie@sha256:1f0dbad1df66647807e6952d1db85d0b2bda7606cb2139d82517e4f009967376
ARG RUNTIME_IMAGE=debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
FROM ${RUST_IMAGE} AS build
# Unset means every core; pass 2 on a shared machine.
ARG CARGO_BUILD_JOBS
ARG CARGO_FEATURES=engine,onnx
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
ARG CARGO_FEATURES=engine,onnx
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
RUN mkdir -p /var/lib/torviello/models && chown -R torviello:torviello /opt/torviello /var/lib/torviello
USER torviello
ENV TORCH_CONFIG=/opt/torviello/config/default.toml \
    TORCH_HOST=127.0.0.1 \
    TORCH_PORT=8000 \
    TORCH_MODEL_REGISTRY=/opt/torviello/config/model-registry.toml \
    TORCH_MODEL_ROOT=/var/lib/torviello/models \
    TORCH_DATABASE_URL=sqlite:///var/lib/torviello/engine.db
EXPOSE 8000
ENTRYPOINT ["/usr/local/bin/torviello-engine"]
