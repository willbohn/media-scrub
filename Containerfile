# Podman-first multi-stage OCI Containerfile (also compatible with Docker & Google Cloud Run)
FROM docker.io/library/rust:1-bookworm AS builder

WORKDIR /src

# Cache dependency layer first
COPY Cargo.toml ./
COPY crates/media-scrub-core/Cargo.toml crates/media-scrub-core/Cargo.toml
COPY crates/media-scrub-cli/Cargo.toml crates/media-scrub-cli/Cargo.toml
COPY crates/media-scrub-server/Cargo.toml crates/media-scrub-server/Cargo.toml
COPY crates/media-scrub-ffi/Cargo.toml crates/media-scrub-ffi/Cargo.toml

# Copy full workspace source and build release binaries
COPY crates/ crates/
RUN cargo build --release --bin media-scrub-server --bin media-scrub

# Minimal non-root runtime stage with ffmpeg for audio/video scrubbing
FROM docker.io/library/debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates ffmpeg \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 10001 --shell /usr/sbin/nologin mediascrub

COPY --from=builder /src/target/release/media-scrub-server /usr/local/bin/media-scrub-server
COPY --from=builder /src/target/release/media-scrub /usr/local/bin/media-scrub

USER mediascrub
ENV PORT=8080
ENV RUST_LOG=info
EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/media-scrub-server"]
