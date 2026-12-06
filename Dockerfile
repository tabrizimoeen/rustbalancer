FROM rust:1.100.1-bookworm AS build
WORKDIR /source
COPY Cargo.toml Cargo.lock ./
COPY apps apps
COPY crates crates
COPY config config
COPY dashboard dashboard
COPY tests tests
COPY benches benches
RUN cargo build --locked --release --package load-balancer \
    && install -Dm755 target/release/load-balancer /out/load-balancer

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /out/load-balancer /usr/local/bin/load-balancer
COPY config/example.toml config/http-example.toml config/
COPY config/deploy/compose.toml config/deploy/
USER 65532:65532
EXPOSE 9080
ENTRYPOINT ["/usr/local/bin/load-balancer"]
CMD ["--config", "config/deploy/compose.toml", "run-http"]
