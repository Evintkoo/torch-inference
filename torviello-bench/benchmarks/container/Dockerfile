# Copyright (c) 2026 Torviello.
# syntax=docker/dockerfile:1
# The capped Linux lane. Build context is the repository root.
FROM python:3.12-slim-bookworm AS base
RUN apt-get update && apt-get install -y --no-install-recommends \
      procps curl ca-certificates build-essential pkg-config openjdk-17-jre-headless \
    && rm -rf /var/lib/apt/lists/*
COPY --from=ghcr.io/astral-sh/uv:latest /uv /usr/local/bin/uv
# oha, the load generator, as a prebuilt Linux binary (arm64 or amd64).
RUN arch="$(dpkg --print-architecture)"; \
    case "$arch" in arm64) asset=oha-linux-arm64;; *) asset=oha-linux-amd64;; esac; \
    curl -fsSL "https://github.com/hatoo/oha/releases/latest/download/$asset" -o /usr/local/bin/oha \
    && chmod +x /usr/local/bin/oha

FROM base AS engine-build
ENV RUSTUP_HOME=/rustup CARGO_HOME=/cargo PATH=/cargo/bin:$PATH LIBTORCH_USE_PYTORCH=1 LIBTORCH_BYPASS_VERSION_CHECK=1
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.85.0
WORKDIR /work
COPY torviello-bench/benchmarks/contenders/_shared/pyproject.toml torviello-bench/benchmarks/contenders/_shared/uv.lock torviello-bench/benchmarks/contenders/_shared/
RUN cd torviello-bench/benchmarks/contenders/_shared && uv sync --frozen --no-install-project
COPY Cargo.toml Cargo.lock ./
COPY torviello-engine ./torviello-engine
RUN . torviello-bench/benchmarks/contenders/_shared/.venv/bin/activate \
    && nice cargo build --release --locked -j 2 --no-default-features --features torchscript -p torviello-engine

FROM base AS lane
WORKDIR /work
COPY . /work
COPY --from=engine-build /work/target/release/torviello-engine /work/target/release/torviello-engine
RUN for app in _shared fastapi_app litserve_app bentoml_app torchserve_app; do \
      (cd torviello-bench/benchmarks/contenders/$app && uv sync --frozen); done
ENV PYTHONPATH=/work/torviello-bench/benchmarks:/work/torviello-bench/benchmarks/contenders/_shared \
    BENCH_LANE=container \
    BENCH_LIBTORCH_LIB=/work/torviello-bench/benchmarks/contenders/_shared/.venv/lib/python3.12/site-packages/torch/lib
ENTRYPOINT ["/work/torviello-bench/benchmarks/contenders/_shared/.venv/bin/python", "-m", "benchlib.compete"]
