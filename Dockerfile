# The proxy image built from this source tree. Used by CI and for testing
# unreleased versions (EK_PROXY_IMAGE). Released versions build their own
# image from the released binary; see src/cage.blood.
FROM debian:stable-slim AS build
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates clang curl git
WORKDIR /src
COPY package.blood package.lock ./
# The Blood version comes from package.blood, the only place that pins it.
RUN version=$(sed -n 's/^ *toolchain: "\(.*\)"/\1/p' package.blood) \
    && curl -fsSL -o /tmp/install.sh "https://raw.githubusercontent.com/anomalyco/blood/v$version/tools/install/install.sh" \
    && sh /tmp/install.sh --version "$version"
COPY src ./src
RUN mkdir -p target && BLOOD_CPU=generic /root/.blood/bin/blood build -o target/ek
FROM debian:stable-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/ek /usr/local/bin/ek
ENTRYPOINT ["ek", "proxy"]
