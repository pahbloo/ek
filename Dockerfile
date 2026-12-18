# The proxy image built from this source tree. Used by CI and for testing
# unreleased versions (EK_PROXY_IMAGE). Released versions build their own
# image from crates.io; see src/cage.rs.
FROM rust:1-slim AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked
FROM debian:stable-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/ek /usr/local/bin/ek
ENTRYPOINT ["ek", "proxy"]
