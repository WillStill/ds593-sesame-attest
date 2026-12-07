# ---- Build stage ----
FROM rust:1-bookworm AS build

# bindgen (libclang) and cmake are needed by native crates in Cargo.lock
RUN apt-get update \
 && apt-get install -y --no-install-recommends clang libclang-dev cmake \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /src

# Install the pinned nightly + components from rust-toolchain.toml in its own cached layer
COPY rust-toolchain.toml ./
RUN rustup toolchain install && rustc --version

# Sesame and Rocket are fetched from GitHub during this step
COPY Cargo.toml Cargo.lock ./
COPY vendor/ vendor/
COPY src/ src/
RUN cargo build --release --locked

# ---- Runtime stage ----
FROM debian:bookworm-slim

# the mysql crate's default native-tls backend links OpenSSL
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates libssl3 \
 && rm -rf /var/lib/apt/lists/*

# FileServer::from("static") is relative, so run from /app
WORKDIR /app
COPY --from=build /src/target/release/ds593-sesame-attest /app/ds593-sesame-attest
COPY static/ /app/static/

ENV ROCKET_ADDRESS=0.0.0.0 \
    ROCKET_PORT=8000

EXPOSE 8000

# DATABASE_URL is read from the environment (default: mysql://root:password@127.0.0.1:3306/poster)
ENTRYPOINT ["/app/ds593-sesame-attest"]
