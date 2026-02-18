# Makefile — Development shortcuts for the blockchain POC.
#
# Usage:
#   make dev          # Run all three services in parallel
#   make dev-rust     # Run just the Rust engine
#   make dev-go       # Run just the Go node
#   make dev-ui       # Run just the dashboard
#   make test         # Run all tests
#   make docker-up    # Build and start everything in Docker
#   make clean        # Remove build artifacts

.PHONY: dev dev-rust dev-go dev-ui test test-rust test-go docker-up clean

# Run all services in parallel (Ctrl+C stops all)
dev:
	@echo "Starting all services..."
	$(MAKE) -j3 dev-rust dev-go dev-ui

dev-rust:
	cd rust-engine && RUST_LOG=info cargo run

dev-go:
	cd go-node && go run .

dev-ui:
	cd dashboard && npm run dev

# Run with two Go nodes for P2P testing
dev-p2p:
	@echo "Starting Rust engine + 2 Go nodes + dashboard..."
	RUST_LOG=info cargo run --manifest-path rust-engine/Cargo.toml & \
	sleep 3 && \
	P2P_PORT=6000 API_PORT=8080 go run ./go-node & \
	sleep 1 && \
	P2P_PORT=6001 API_PORT=8081 SEED_PEERS=localhost:6000 go run ./go-node & \
	cd dashboard && npm run dev

test: test-rust test-go

test-rust:
	cd rust-engine && cargo test

test-go:
	cd go-node && go test ./...

docker-up:
	docker-compose up --build

docker-down:
	docker-compose down

clean:
	cd rust-engine && cargo clean
	cd go-node && rm -f go-node
	cd dashboard && rm -rf dist node_modules/.vite
