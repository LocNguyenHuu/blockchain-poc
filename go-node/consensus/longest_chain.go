// consensus/longest_chain.go — Longest-chain consensus rule.
//
// When a peer sends us their chain, we compare its length to ours.
// If it is longer AND valid (verified by the Rust engine), we replace
// our chain. This is the classic Nakamoto consensus rule: the heaviest
// chain wins.
//
// This package provides a clean interface over the engine client's
// chain replacement calls, making it easy to test and reason about.

package consensus

import (
	"fmt"
	"log"

	"blockchain-poc/go-node/engine"
	"blockchain-poc/go-node/types"
)

// Manager evaluates incoming chains and applies longest-chain consensus.
type Manager struct {
	engine *engine.Client
}

// NewManager creates a consensus manager backed by the Rust engine.
func NewManager(eng *engine.Client) *Manager {
	return &Manager{engine: eng}
}

// EvaluateChain checks if the incoming chain should replace ours.
//
// Steps:
//   1. Compare the incoming chain length to the current chain length.
//   2. If incoming is longer, validate it via the Rust engine.
//   3. If valid, replace our chain.
//
// Returns true if the chain was replaced, false otherwise.
func (m *Manager) EvaluateChain(incoming []types.Block) (bool, error) {
	if len(incoming) == 0 {
		return false, nil
	}

	// Get our current chain length
	current, err := m.engine.GetChainLength()
	if err != nil {
		return false, fmt.Errorf("get current chain length: %w", err)
	}

	if len(incoming) <= current.Length {
		// Incoming chain is not longer — no replacement
		return false, nil
	}

	// Incoming chain is longer — validate before accepting
	valid, err := m.engine.ValidateChain(incoming)
	if err != nil {
		return false, fmt.Errorf("validate incoming chain: %w", err)
	}
	if !valid {
		log.Printf("consensus: rejected incoming chain (length=%d) — failed validation", len(incoming))
		return false, nil
	}

	// Valid and longer — replace
	replaced, err := m.engine.ReplaceChain(incoming)
	if err != nil {
		return false, fmt.Errorf("replace chain: %w", err)
	}

	if replaced {
		log.Printf("consensus: chain replaced (new length=%d)", len(incoming))
	}

	return replaced, nil
}
