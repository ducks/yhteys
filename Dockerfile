FROM rust:1.100-slim-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src src
COPY examples/art/yhteys.toml examples/art/yhteys.toml
RUN --mount=type=bind,target=/context --mount=type=tmpfs,target=/scratch \
    set -eu; \
    if [ -f /context/vendor.tar.gz ]; then \
        tar xzf /context/vendor.tar.gz -C /scratch; \
        export CARGO_HOME=/scratch/cargo; \
    fi; \
    CARGO_TARGET_DIR=/scratch/target cargo build --locked --release; \
    cp /scratch/target/release/yhteys /app/yhteys; \
    ./yhteys --version
FROM debian:bookworm-slim
COPY --from=build /app/yhteys /usr/local/bin/yhteys
USER 65534:65534
WORKDIR /work
ENTRYPOINT ["yhteys"]
