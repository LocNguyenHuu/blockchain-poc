# Dockerfile for the Rust mining engine.
# Multi-stage build: compile in a full Rust image, run in a minimal Debian image.
# This keeps the final image small (~100MB) compared to the Rust compiler image (~1.5GB).

# ── Stage 1: Build ──────────────────────────────────────────────────────────
FROM rust:1.75-slim AS builder

WORKDIR /app

# Copy dependency manifests first for better Docker layer caching.
# If only source files change, Cargo.toml dependencies won't be re-downloaded.
COPY Cargo.toml Cargo.lock* ./

# Create a stub main.rs so cargo can fetch and compile dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release

# Now copy the real source and build
COPY src ./src
# Touch main.rs to invalidate the cached stub build
RUN touch src/main.rs && cargo build --release

# ── Stage 2: Runtime ─────────────────────────────────────────────────────────
FROM debian:bookworm-slim

# Install OpenSSL runtime (needed by some Rust TLS crates)
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/rust-engine .

# Default environment — override in docker-compose.yml
ENV PORT=9090 \
    INITIAL_DIFFICULTY=4 \
    RUST_LOG=info

EXPOSE 9090
CMD ["./rust-engine"]
