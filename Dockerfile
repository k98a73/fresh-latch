FROM rust:1-trixie AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
COPY database/ database/
COPY src/ src/
RUN cargo build --locked --release --bin fresh-latch

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && install -d -o 10001 -g 10001 /app/storage
WORKDIR /app
COPY --from=build /build/target/release/fresh-latch /app/fresh-latch
ENV SERVER_HOST=0.0.0.0 SERVER_PORT=8080 SERVER_SHUTDOWN_TIMEOUT=8
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["/app/fresh-latch"]
