FROM rust:1.100.1-bookworm AS build
ARG CARGO_HTTP_MULTIPLEXING=false
ARG CARGO_HTTP_TIMEOUT=120
ARG CARGO_NET_RETRY=5
WORKDIR /source
COPY Cargo.toml Cargo.lock ./
COPY apps apps
COPY crates crates
COPY config config
COPY dashboard dashboard
COPY tests tests
COPY benches benches
# Keep downloaded crates across retries, including failed builds.
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
    cargo build --locked --release --package load-balancer \
    && install -Dm755 target/release/load-balancer /out/load-balancer

FROM debian:bookworm-slim
RUN apt-get -o Acquire::Retries=3 -o Acquire::http::Timeout=30 \
        -o Acquire::https::Timeout=30 -o APT::Update::Error-Mode=any update \
    && apt-get -o Acquire::Retries=3 -o Acquire::http::Timeout=30 \
        -o Acquire::https::Timeout=30 install -y --no-install-recommends curl \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /out/load-balancer /usr/local/bin/load-balancer
COPY config/example.toml config/http-example.toml config/
COPY config/deploy/compose.toml config/deploy/
USER 65532:65532
EXPOSE 9080
ENTRYPOINT ["/usr/local/bin/load-balancer"]
CMD ["--config", "config/deploy/compose.toml", "run-http"]
