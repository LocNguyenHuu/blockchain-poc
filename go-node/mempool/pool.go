// mempool/pool.go — In-memory transaction pool (mempool).
//
// The mempool holds transactions that have been submitted but not yet included
// in a mined block. It is thread-safe via sync.RWMutex: multiple goroutines
// can read concurrently, but writes are exclusive.
//
// When a block is mined, the mined transactions are removed from the pool.
// Duplicate transactions (same ID) are silently ignored.

package mempool

import (
	"sync"

	"blockchain-poc/go-node/types"
)

// Pool is a thread-safe collection of pending transactions.
type Pool struct {
	mu           sync.RWMutex
	transactions []types.Transaction
}

// NewPool creates an empty transaction pool.
func NewPool() *Pool {
	return &Pool{
		transactions: make([]types.Transaction, 0),
	}
}

// Add inserts a transaction into the pool if it is not already present.
// Duplicate IDs are silently ignored to prevent double-spending the same tx.
func (p *Pool) Add(tx types.Transaction) {
	p.mu.Lock()
	defer p.mu.Unlock()

	// Check for duplicate ID
	for _, existing := range p.transactions {
		if existing.ID == tx.ID {
			return
		}
	}
	p.transactions = append(p.transactions, tx)
}

// GetAll returns a snapshot of all current transactions.
// The caller receives a copy, so the pool can be safely modified concurrently.
func (p *Pool) GetAll() []types.Transaction {
	p.mu.RLock()
	defer p.mu.RUnlock()

	result := make([]types.Transaction, len(p.transactions))
	copy(result, p.transactions)
	return result
}

// Remove deletes transactions from the pool by their IDs.
// Called after a block is mined to clear out the transactions it included.
func (p *Pool) Remove(ids []string) {
	p.mu.Lock()
	defer p.mu.Unlock()

	idSet := make(map[string]bool, len(ids))
	for _, id := range ids {
		idSet[id] = true
	}

	filtered := p.transactions[:0] // Reuse underlying array
	for _, tx := range p.transactions {
		if !idSet[tx.ID] {
			filtered = append(filtered, tx)
		}
	}
	p.transactions = filtered
}

// Clear removes all transactions from the pool.
func (p *Pool) Clear() {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.transactions = p.transactions[:0]
}

// Count returns the number of transactions currently in the pool.
func (p *Pool) Count() int {
	p.mu.RLock()
	defer p.mu.RUnlock()
	return len(p.transactions)
}
