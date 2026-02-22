// api/handlers.go — HTTP handler functions for the Go node's public REST API.
//
// These handlers are called by the dashboard frontend. They:
//   - Proxy chain/block data from the Rust engine
//   - Manage the mempool (transactions not yet mined)
//   - Trigger mining via the Rust engine
//   - Proxy wallet operations to the Rust engine
//
// Handlers are kept thin: they parse requests, delegate to the engine client
// or mempool, and write JSON responses. No business logic lives here.

package api

import (
	"encoding/json"
	"fmt"
	"log"
	"net/http"
	"time"

	"blockchain-poc/go-node/engine"
	"blockchain-poc/go-node/mempool"
	"blockchain-poc/go-node/types"
)

// Handler holds dependencies needed by all HTTP handlers.
type Handler struct {
	Engine       *engine.Client
	Mempool      *mempool.Pool
	Hub          *Hub
	GetPeersFunc func() []types.PeerInfo // Injected by main.go with gossip manager data
}

// NewHandler wires up the handler with its dependencies.
func NewHandler(eng *engine.Client, pool *mempool.Pool, hub *Hub) *Handler {
	return &Handler{
		Engine:  eng,
		Mempool: pool,
		Hub:     hub,
	}
}

// writeJSON writes a JSON response with the given status code.
func writeJSON(w http.ResponseWriter, status int, v interface{}) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	if err := json.NewEncoder(w).Encode(v); err != nil {
		log.Printf("writeJSON: %v", err)
	}
}

// writeError writes a JSON error response.
func writeError(w http.ResponseWriter, status int, msg string) {
	writeJSON(w, status, map[string]string{"error": msg})
}

// GetChain proxies the full chain from the Rust engine.
// GET /api/chain
func (h *Handler) GetChain(w http.ResponseWriter, r *http.Request) {
	chain, err := h.Engine.GetChain()
	if err != nil {
		log.Printf("GetChain: %v", err)
		writeError(w, http.StatusBadGateway, "failed to fetch chain from engine")
		return
	}
	writeJSON(w, http.StatusOK, chain)
}

// GetChainStats returns summary statistics about the current chain.
// GET /api/chain/stats
func (h *Handler) GetChainStats(w http.ResponseWriter, r *http.Request) {
	chainLen, err := h.Engine.GetChainLength()
	if err != nil {
		log.Printf("GetChainStats: %v", err)
		writeError(w, http.StatusBadGateway, "failed to fetch chain stats from engine")
		return
	}

	// Fetch difficulty from full chain response
	chain, err := h.Engine.GetChain()
	if err != nil {
		log.Printf("GetChainStats difficulty: %v", err)
		writeError(w, http.StatusBadGateway, "failed to fetch chain difficulty")
		return
	}

	writeJSON(w, http.StatusOK, map[string]interface{}{
		"length":     chainLen.Length,
		"tip_hash":   chainLen.TipHash,
		"difficulty": chain.Difficulty,
		"hashrate":   0,      // Updated in Sprint 4 with timing data
		"is_mining":  false,  // Updated in Sprint 3 with mining state
	})
}

// PostTransaction accepts a transaction, validates basic fields, and adds it to the mempool.
// POST /api/transactions
func (h *Handler) PostTransaction(w http.ResponseWriter, r *http.Request) {
	var tx types.Transaction
	if err := json.NewDecoder(r.Body).Decode(&tx); err != nil {
		writeError(w, http.StatusBadRequest, "invalid transaction JSON")
		return
	}

	// Basic field validation
	if tx.From == "" {
		writeError(w, http.StatusBadRequest, "from address is required")
		return
	}
	// For deploy transactions, 'to' can be empty and amount can be 0
	if tx.TxType != "deploy" {
		if tx.To == "" {
			writeError(w, http.StatusBadRequest, "to address is required")
			return
		}
		if tx.TxType != "call" && tx.Amount <= 0 {
			writeError(w, http.StatusBadRequest, "amount must be positive")
			return
		}
	}
	if tx.Signature == "" {
		writeError(w, http.StatusBadRequest, "signature is required")
		return
	}

	// Generate an ID and timestamp if not provided
	if tx.ID == "" {
		tx.ID = fmt.Sprintf("%d", time.Now().UnixNano())
	}
	if tx.Timestamp == 0 {
		tx.Timestamp = time.Now().Unix()
	}

	h.Mempool.Add(tx)
	toAddr := tx.To
	if len(toAddr) > 8 {
		toAddr = toAddr[:8] + "..."
	}
	fromAddr := tx.From
	if len(fromAddr) > 8 {
		fromAddr = fromAddr[:8] + "..."
	}
	log.Printf("Transaction added to mempool: %s (type=%s, %.2f from %s to %s)",
		tx.ID, tx.TxType, tx.Amount, fromAddr, toAddr)

	// Notify WebSocket clients about the new transaction
	h.Hub.Broadcast("new_tx", tx)

	writeJSON(w, http.StatusOK, map[string]string{
		"id":     tx.ID,
		"status": "accepted",
	})
}

// GetMempool returns all transactions currently in the mempool.
// GET /api/mempool
func (h *Handler) GetMempool(w http.ResponseWriter, r *http.Request) {
	txns := h.Mempool.GetAll()
	if txns == nil {
		txns = []types.Transaction{}
	}
	writeJSON(w, http.StatusOK, map[string]interface{}{
		"transactions": txns,
		"count":        len(txns),
	})
}

// PostMine triggers block mining using the current mempool transactions.
// POST /api/mine
func (h *Handler) PostMine(w http.ResponseWriter, r *http.Request) {
	// Parse optional miner_address from request body
	var mineReq struct {
		MinerAddress string `json:"miner_address"`
	}
	// Ignore decode errors — miner_address is optional
	_ = json.NewDecoder(r.Body).Decode(&mineReq)

	// Get pending transactions from the mempool
	txns := h.Mempool.GetAll()

	// Fetch current difficulty from the engine
	chain, err := h.Engine.GetChain()
	if err != nil {
		writeError(w, http.StatusBadGateway, "failed to fetch chain state")
		return
	}

	log.Printf("Mining started: %d transactions, difficulty %d", len(txns), chain.Difficulty)
	h.Hub.Broadcast("mining_started", map[string]interface{}{})

	start := time.Now()
	result, err := h.Engine.MineBlock(txns, chain.Difficulty, mineReq.MinerAddress)
	if err != nil {
		log.Printf("Mining failed: %v", err)
		writeError(w, http.StatusInternalServerError, "mining failed: "+err.Error())
		return
	}

	block := result.Block
	elapsed := time.Since(start)
	log.Printf("Block mined: index=%d hash=%s... in %dms", block.Index, block.Hash[:12], elapsed.Milliseconds())

	// Remove mined transactions from the mempool
	minedIDs := make([]string, len(txns))
	for i, tx := range txns {
		minedIDs[i] = tx.ID
	}
	h.Mempool.Remove(minedIDs)

	// Broadcast mining complete event to WebSocket clients
	h.Hub.Broadcast("mining_complete", map[string]interface{}{
		"block_index": block.Index,
		"duration_ms": elapsed.Milliseconds(),
	})
	h.Hub.Broadcast("new_block", block)

	// Broadcast contract events from transaction receipts
	for _, receipt := range result.Receipts {
		if receipt.ContractAddress == nil {
			continue
		}
		// Determine event type from the original transaction
		for _, tx := range txns {
			if tx.ID == receipt.TxID {
				switch tx.TxType {
				case "deploy":
					h.Hub.Broadcast("contract_deployed", map[string]interface{}{
						"tx_id":            receipt.TxID,
						"contract_address": *receipt.ContractAddress,
						"success":          receipt.Success,
						"gas_used":         receipt.GasUsed,
					})
				case "call":
					h.Hub.Broadcast("contract_called", map[string]interface{}{
						"tx_id":            receipt.TxID,
						"contract_address": *receipt.ContractAddress,
						"success":          receipt.Success,
						"gas_used":         receipt.GasUsed,
					})
				}
				break
			}
		}
	}

	writeJSON(w, http.StatusOK, result)
}

// NewWallet generates a new wallet keypair via the Rust engine.
// POST /api/wallet/new
func (h *Handler) NewWallet(w http.ResponseWriter, r *http.Request) {
	wallet, err := h.Engine.GenerateWallet()
	if err != nil {
		log.Printf("NewWallet: %v", err)
		writeError(w, http.StatusBadGateway, "failed to generate wallet")
		return
	}
	writeJSON(w, http.StatusOK, wallet)
}

// GetPeers returns the list of currently connected P2P peers.
// GET /api/peers
func (h *Handler) GetPeers(w http.ResponseWriter, r *http.Request) {
	peers := []types.PeerInfo{}
	if h.GetPeersFunc != nil {
		peers = h.GetPeersFunc()
	}
	writeJSON(w, http.StatusOK, map[string]interface{}{
		"peers": peers,
	})
}

// GetState returns the full world state (balances and contracts) from the Rust engine.
// GET /api/state
func (h *Handler) GetState(w http.ResponseWriter, r *http.Request) {
	state, err := h.Engine.GetState()
	if err != nil {
		log.Printf("GetState: %v", err)
		writeError(w, http.StatusBadGateway, "failed to fetch state from engine")
		return
	}
	writeJSON(w, http.StatusOK, state)
}

// GetBalance returns the token balance for a single account address.
// GET /api/state/balance/{address}
func (h *Handler) GetBalance(w http.ResponseWriter, r *http.Request) {
	address := r.PathValue("address")
	if address == "" {
		writeError(w, http.StatusBadRequest, "address is required")
		return
	}

	balance, err := h.Engine.GetBalance(address)
	if err != nil {
		log.Printf("GetBalance: %v", err)
		writeError(w, http.StatusBadGateway, "failed to fetch balance from engine")
		return
	}
	writeJSON(w, http.StatusOK, balance)
}

// GetContract returns details about a deployed contract.
// GET /api/state/contract/{address}
func (h *Handler) GetContract(w http.ResponseWriter, r *http.Request) {
	address := r.PathValue("address")
	if address == "" {
		writeError(w, http.StatusBadRequest, "address is required")
		return
	}

	contract, err := h.Engine.GetContract(address)
	if err != nil {
		log.Printf("GetContract: %v", err)
		writeError(w, http.StatusNotFound, "contract not found: "+address)
		return
	}
	writeJSON(w, http.StatusOK, contract)
}

// ExecuteContract performs a dry-run contract execution without persisting state.
// POST /api/contracts/execute
func (h *Handler) ExecuteContract(w http.ResponseWriter, r *http.Request) {
	var req types.ExecuteRequest
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		writeError(w, http.StatusBadRequest, "invalid JSON")
		return
	}
	if req.Address == "" {
		writeError(w, http.StatusBadRequest, "contract address is required")
		return
	}

	result, err := h.Engine.ExecuteContract(req)
	if err != nil {
		log.Printf("ExecuteContract: %v", err)
		writeError(w, http.StatusBadGateway, "failed to execute contract: "+err.Error())
		return
	}
	writeJSON(w, http.StatusOK, result)
}

// ParseProgram validates smart contract assembly code without executing it.
// POST /api/vm/parse
func (h *Handler) ParseProgram(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Code string `json:"code"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		writeError(w, http.StatusBadRequest, "invalid JSON")
		return
	}
	if req.Code == "" {
		writeError(w, http.StatusBadRequest, "code is required")
		return
	}

	result, err := h.Engine.ParseProgram(req.Code)
	if err != nil {
		log.Printf("ParseProgram: %v", err)
		writeError(w, http.StatusBadGateway, "failed to parse program via engine")
		return
	}
	writeJSON(w, http.StatusOK, result)
}
