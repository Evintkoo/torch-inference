# Copyright (c) 2026 Torviello.
# syntax=docker/dockerfile:1
# Self-hosted deployment image of the engine with the release `engine` profile
# (ONNX Runtime linked in). Build context is the repository root.
# Built from source rather than from the release archive: the archive exists only
# for x86_64 Linux and for tagged versions, and this builds arm64 and any commit.
# Debian trixie in both stages keeps the C and C++ runtimes identical.
FROM rust:1.96-trixie@sha256:1f0dbad1df66647807e6952d1db85d0b2bda7606cb2139d82517e4f009967376 AS build
ARG CARGO_FEATURES=engine,onnx
ENV CARGO_BUILD_JOBS=2
# torviello-engine/.cargo/config.toml links the Linux targets with clang.
RUN apt-get update \
    && apt-get install -y --no-install-recommends clang \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY LICENSE ./LICENSE
COPY torviello-engine/Cargo.toml torviello-engine/Cargo.lock ./torviello-engine/
COPY torviello-engine/.cargo ./torviello-engine/.cargo
COPY torviello-engine/services/engine ./torviello-engine/services/engine
COPY torviello-engine/crates ./torviello-engine/crates
COPY torviello-engine/contracts ./torviello-engine/contracts
COPY torviello-engine/config ./torviello-engine/config
WORKDIR /src/torviello-engine
RUN nice -n 10 cargo build --release --locked --no-default-features --features "${CARGO_FEATURES}"

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
LABEL org.opencontainers.image.title="torviello-engine-serve" \
      org.opencontainers.image.licenses="LicenseRef-Torviello-Source-Available-1.0"
# curl runs the health probes from inside the container, where a loopback-only
# engine is reachable.
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 torviello \
    && useradd --system --uid 10001 --gid 10001 --home-dir /opt/torviello --shell /usr/sbin/nologin torviello \
    && mkdir -p /var/lib/torviello/models \
    && chown -R 10001:10001 /var/lib/torviello
# The layout mirrors the paths that config/default.toml names.
WORKDIR /opt/torviello
COPY --from=build /src/torviello-engine/target/release/torviello-engine /usr/local/bin/torviello-engine
COPY torviello-engine/config ./torviello-engine/config
COPY torviello-engine/services/engine/api/contracts/schema.json ./torviello-engine/services/engine/api/contracts/schema.json
COPY LICENSE NOTICE COMMERCIAL_LICENSE.md /usr/share/doc/torviello/
COPY torviello-engine/services/engine/assets/scalar.LICENSE.txt /usr/share/doc/torviello/scalar.LICENSE.txt
USER 10001:10001
ENV TORCH_CONFIG=/opt/torviello/torviello-engine/config/default.toml \
    TORCH_HOST=127.0.0.1 \
    TORCH_PORT=8000 \
    TORCH_MODEL_ROOT=/var/lib/torviello/models \
    TORCH_DATABASE_URL=sqlite:///var/lib/torviello/engine.db
EXPOSE 8000
ENTRYPOINT ["/usr/local/bin/torviello-engine"]
