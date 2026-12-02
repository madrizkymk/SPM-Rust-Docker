FROM rust:slim-bookworm AS builder

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

COPY . .

RUN cargo build --release --bin dash_rust-cli

FROM debian:bookworm-slim AS runtime

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/dash_rust-cli /app/dash_rust-cli
COPY --from=builder /app/config /app/config
COPY --from=builder /app/assets /app/assets

EXPOSE 5150

CMD ["./dash_rust-cli", "start", "--environment", "production"]
