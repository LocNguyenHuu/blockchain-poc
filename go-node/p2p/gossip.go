// p2p/gossip.go — Gossip protocol for block and transaction propagation.
//
// The GossipManager maintains the list of connected peers and handles
// all incoming P2P messages. When it receives a new block or transaction,
// it validates it and re-broadcasts to other peers (excluding the sender
// to prevent broadcast storms).
//
// Deduplication: recently-seen block hashes are tracked to avoid
// re-processing and re-broadcasting messages we already handled.

package p2p

import (
	"encoding/json"
	"log"
	"net"
	"strings"
	"sync"
	"time"

	"blockchain-poc/go-node/engine"
	"blockchain-poc/go-node/mempool"
	"blockchain-poc/go-node/types"
)

// GossipManager manages all peer connections and the gossip protocol.
type GossipManager struct {
	mu         sync.RWMutex
	peers      []*Peer
	engine     *engine.Client
	pool       *mempool.Pool
	seenBlocks map[string]time.Time // hash → time seen, for deduplication
	onNewBlock func(block types.Block) // called when a valid new block is received
}

// NewGossipManager creates a new gossip manager.
// onNewBlock is called (e.g. to broadcast via WebSocket) when a new block arrives from a peer.
func NewGossipManager(eng *engine.Client, pool *mempool.Pool, onNewBlock func(types.Block)) *GossipManager {
	return &GossipManager{
		peers:      make([]*Peer, 0),
		engine:     eng,
		pool:       pool,
		seenBlocks: make(map[string]time.Time),
		onNewBlock: onNewBlock,
	}
}

// AddPeer registers a new peer with the manager.
func (g *GossipManager) AddPeer(peer *Peer) {
	g.mu.Lock()
	defer g.mu.Unlock()
	g.peers = append(g.peers, peer)
	log.Printf("gossip: peer added %s (total: %d)", peer.Address, len(g.peers))
}

// RemovePeer removes a disconnected peer from the manager.
func (g *GossipManager) RemovePeer(peer *Peer) {
	g.mu.Lock()
	defer g.mu.Unlock()
	filtered := g.peers[:0]
	for _, p := range g.peers {
		if p != peer {
			filtered = append(filtered, p)
		}
	}
	g.peers = filtered
	log.Printf("gossip: peer removed %s (total: %d)", peer.Address, len(g.peers))
}

// GetPeers returns a snapshot of connected peers for display.
func (g *GossipManager) GetPeers() []types.PeerInfo {
	g.mu.RLock()
	defer g.mu.RUnlock()
	info := make([]types.PeerInfo, len(g.peers))
	for i, p := range g.peers {
		info[i] = types.PeerInfo{
			Address:     p.Address,
			ConnectedAt: p.ConnectedAt.Format(time.RFC3339),
		}
	}
	return info
}

// ConnectTo dials a peer and starts its read loop.
// Used at startup to connect to seed peers.
func (g *GossipManager) ConnectTo(addr string) {
	conn, err := net.DialTimeout("tcp", addr, 5*time.Second)
	if err != nil {
		log.Printf("gossip: failed to connect to seed peer %s: %v", addr, err)
		return
	}

	peer := NewPeer(conn, addr)
	g.AddPeer(peer)
	log.Printf("gossip: connected to seed peer %s", addr)

	// Request the peer's chain so we can sync up
	if err := peer.Send(MsgRequestChain, map[string]interface{}{}); err != nil {
		log.Printf("gossip: failed to request chain from %s: %v", addr, err)
	}

	go func() {
		peer.ReadLoop(g.HandleMessage)
		g.RemovePeer(peer)
	}()
}

// ConnectToSeedPeers parses the SEED_PEERS env value and connects to each.
// seedPeers is a comma-separated list of host:port addresses.
func (g *GossipManager) ConnectToSeedPeers(seedPeers string) {
	if seedPeers == "" {
		return
	}
	for _, addr := range strings.Split(seedPeers, ",") {
		addr = strings.TrimSpace(addr)
		if addr != "" {
			go g.ConnectTo(addr)
		}
	}
}

// BroadcastBlock sends a new block to all known peers (except the sender, if any).
func (g *GossipManager) BroadcastBlock(block types.Block, exclude *Peer) {
	g.mu.RLock()
	defer g.mu.RUnlock()
	for _, peer := range g.peers {
		if peer == exclude {
			continue
		}
		if err := peer.Send(MsgNewBlock, block); err != nil {
			log.Printf("gossip: failed to broadcast block to %s: %v", peer.Address, err)
		}
	}
}

// BroadcastTransaction sends a transaction to all known peers.
func (g *GossipManager) BroadcastTransaction(tx types.Transaction) {
	g.mu.RLock()
	defer g.mu.RUnlock()
	for _, peer := range g.peers {
		if err := peer.Send(MsgNewTx, tx); err != nil {
			log.Printf("gossip: failed to broadcast tx to %s: %v", peer.Address, err)
		}
	}
}

// HandleMessage routes an incoming P2P message to the appropriate handler.
// Called from each peer's ReadLoop goroutine.
func (g *GossipManager) HandleMessage(msg Message, sender *Peer) {
	switch msg.Type {

	case MsgNewBlock:
		var block types.Block
		if err := json.Unmarshal(msg.Payload, &block); err != nil {
			log.Printf("gossip: invalid new_block payload from %s: %v", sender.Address, err)
			return
		}
		g.handleNewBlock(block, sender)

	case MsgNewTx:
		var tx types.Transaction
		if err := json.Unmarshal(msg.Payload, &tx); err != nil {
			log.Printf("gossip: invalid new_tx payload from %s: %v", sender.Address, err)
			return
		}
		// Add to mempool (Pool.Add deduplicates by ID)
		g.pool.Add(tx)
		log.Printf("gossip: received tx %s from peer %s", tx.ID, sender.Address)

	case MsgRequestChain:
		// Peer wants our chain — send it back
		chain, err := g.engine.GetChain()
		if err != nil {
			log.Printf("gossip: failed to get chain for peer %s: %v", sender.Address, err)
			return
		}
		if err := sender.Send(MsgRespondChain, types.RespondChainPayload{Blocks: chain.Blocks}); err != nil {
			log.Printf("gossip: failed to send chain to %s: %v", sender.Address, err)
		}

	case MsgRespondChain:
		var payload types.RespondChainPayload
		if err := json.Unmarshal(msg.Payload, &payload); err != nil {
			log.Printf("gossip: invalid respond_chain payload from %s: %v", sender.Address, err)
			return
		}
		g.handleRespondChain(payload.Blocks)

	case MsgPing:
		// No-op: connection keepalive

	default:
		log.Printf("gossip: unknown message type '%s' from %s", msg.Type, sender.Address)
	}
}

// handleNewBlock processes an incoming block from a peer.
// If the block is new and valid, it is added to the chain and re-broadcast.
func (g *GossipManager) handleNewBlock(block types.Block, sender *Peer) {
	// Deduplication check — have we seen this block hash before?
	g.mu.Lock()
	if _, seen := g.seenBlocks[block.Hash]; seen {
		g.mu.Unlock()
		return
	}
	g.seenBlocks[block.Hash] = time.Now()
	// Clean up old entries (keep last 100 hashes)
	if len(g.seenBlocks) > 100 {
		for h := range g.seenBlocks {
			delete(g.seenBlocks, h)
			break
		}
	}
	g.mu.Unlock()

	// Ask the Rust engine to validate this block
	valid, err := g.engine.ValidateChain([]types.Block{block})
	if err != nil {
		log.Printf("gossip: block validation error: %v", err)
		return
	}
	if !valid {
		log.Printf("gossip: received invalid block (index=%d) from %s", block.Index, sender.Address)
		return
	}

	log.Printf("gossip: received new valid block (index=%d hash=%s...) from %s",
		block.Index, block.Hash[:12], sender.Address)

	// Forward to other peers (not back to sender)
	g.BroadcastBlock(block, sender)

	// Notify our WebSocket clients
	if g.onNewBlock != nil {
		g.onNewBlock(block)
	}
}

// handleRespondChain processes a full chain received from a peer.
// Applies longest-chain consensus: replace our chain if the peer's is longer and valid.
func (g *GossipManager) handleRespondChain(blocks []types.Block) {
	if len(blocks) == 0 {
		return
	}

	replaced, err := g.engine.ReplaceChain(blocks)
	if err != nil {
		log.Printf("gossip: chain replace error: %v", err)
		return
	}

	if replaced {
		log.Printf("gossip: our chain was replaced with a longer chain (%d blocks)", len(blocks))
	}
}
