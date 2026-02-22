// api/router.go — HTTP router setup for the Go node's public API.
//
// Uses the standard library's http.ServeMux to register all routes.
// CORS headers are added via a middleware wrapper so the React dashboard
// can make cross-origin requests during development.

package api

import (
	"net/http"
)

// NewRouter creates the HTTP mux with all routes registered.
// The hub is needed for the WebSocket upgrade handler.
func NewRouter(h *Handler) http.Handler {
	mux := http.NewServeMux()

	// Chain endpoints
	mux.HandleFunc("GET /api/chain", h.GetChain)
	mux.HandleFunc("GET /api/chain/stats", h.GetChainStats)

	// Transaction endpoints
	mux.HandleFunc("POST /api/transactions", h.PostTransaction)
	mux.HandleFunc("GET /api/mempool", h.GetMempool)

	// Mining
	mux.HandleFunc("POST /api/mine", h.PostMine)

	// Wallet
	mux.HandleFunc("POST /api/wallet/new", h.NewWallet)

	// Peers
	mux.HandleFunc("GET /api/peers", h.GetPeers)

	// State (balances, contracts)
	mux.HandleFunc("GET /api/state", h.GetState)
	mux.HandleFunc("GET /api/state/balance/{address}", h.GetBalance)
	mux.HandleFunc("GET /api/state/contract/{address}", h.GetContract)

	// VM (smart contract tools)
	mux.HandleFunc("POST /api/vm/parse", h.ParseProgram)

	// Contracts (dry-run execution)
	mux.HandleFunc("POST /api/contracts/execute", h.ExecuteContract)

	// WebSocket — upgraded from HTTP GET
	mux.HandleFunc("GET /api/ws", func(w http.ResponseWriter, r *http.Request) {
		ServeWs(h.Hub, w, r)
	})

	// Wrap the mux with CORS middleware
	return corsMiddleware(mux)
}

// corsMiddleware adds CORS headers to allow the dashboard to call this API.
// In production you would restrict Allow-Origin to specific domains.
func corsMiddleware(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Access-Control-Allow-Origin", "*")
		w.Header().Set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
		w.Header().Set("Access-Control-Allow-Headers", "Content-Type")

		// Respond to preflight requests immediately
		if r.Method == http.MethodOptions {
			w.WriteHeader(http.StatusNoContent)
			return
		}

		next.ServeHTTP(w, r)
	})
}
