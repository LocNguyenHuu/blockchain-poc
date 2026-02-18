# Dockerfile for the Go node coordinator.
# Multi-stage build: compile in golang image, run in Alpine for a small final image.

# ── Stage 1: Build ──────────────────────────────────────────────────────────
FROM golang:1.21-alpine AS builder

WORKDIR /app

# Copy go.mod and go.sum first for dependency caching
COPY go.mod go.sum* ./
RUN go mod download

# Copy source and build
COPY . .
RUN go build -o go-node .

# ── Stage 2: Runtime ─────────────────────────────────────────────────────────
FROM alpine:3.19

RUN apk add --no-cache ca-certificates

WORKDIR /app
COPY --from=builder /app/go-node .

# Default environment — override in docker-compose.yml
ENV API_PORT=8080 \
    P2P_PORT=6000 \
    RUST_ENGINE_URL=http://rust-engine:9090 \
    SEED_PEERS=""

EXPOSE 8080 6000
CMD ["./go-node"]
