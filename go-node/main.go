// main.go — Entry point for the Go node coordinator.
//
// Wires together all services:
//   - Rust engine HTTP client
//   - In-memory mempool
//   - WebSocket hub for live dashboard updates
//   - P2P TCP server for peer gossip
//   - REST API server for the dashboard frontend
//
// Configuration via environment variables:
//   API_PORT          — HTTP port (default: 8080)
//   P2P_PORT          — TCP gossip port (default: 6000)
//   RUST_ENGINE_URL   — Rust engine base URL (default: http://localhost:9090)
//   SEED_PEERS        — Comma-separated peer addresses to connect to on startup

package main

import (
	"fmt"
	"log"
	"net/http"
	"os"

	"blockchain-poc/go-node/api"
	"blockchain-poc/go-node/engine"
	"blockchain-poc/go-node/mempool"
	"blockchain-poc/go-node/p2p"
	"blockchain-poc/go-node/types"
)

func getEnv(key, fallback string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return fallback
}

func main() {
	// Load configuration from environment
	apiPort := getEnv("API_PORT", "8080")
	p2pPort := getEnv("P2P_PORT", "6000")
	engineURL := getEnv("RUST_ENGINE_URL", "http://localhost:9090")
	seedPeers := getEnv("SEED_PEERS", "")

	log.Printf("Starting Go node (API: %s, P2P: %s, Engine: %s)", apiPort, p2pPort, engineURL)

	// Create the Rust engine client
	eng := engine.NewClient(engineURL)

	// Create the in-memory mempool
	pool := mempool.NewPool()

	// Create the WebSocket hub and start its event loop
	hub := api.NewHub()
	go hub.Run()

	// Create the gossip manager, wiring it to broadcast blocks via WebSocket
	gossip := p2p.NewGossipManager(eng, pool, func(block types.Block) {
		hub.Broadcast("new_block", block)
	})

	// Start the P2P TCP server in the background
	p2pAddr := fmt.Sprintf("0.0.0.0:%s", p2pPort)
	tcpServer := p2p.NewTCPServer(p2pAddr, gossip)
	go tcpServer.Listen()

	// Connect to seed peers in the background (non-blocking; retries handled by ConnectTo)
	go gossip.ConnectToSeedPeers(seedPeers)

	// Create the HTTP handler with all dependencies
	h := api.NewHandler(eng, pool, hub)

	// Wire the API router — note: GetPeers needs the gossip manager for Sprint 3
	// We override the GetPeers closure here to use real peer data
	h.GetPeersFunc = gossip.GetPeers

	router := api.NewRouter(h)

	// Start the HTTP server
	httpAddr := fmt.Sprintf("0.0.0.0:%s", apiPort)
	log.Printf("HTTP API listening on %s", httpAddr)
	if err := http.ListenAndServe(httpAddr, router); err != nil {
		log.Fatalf("HTTP server failed: %v", err)
	}
}
