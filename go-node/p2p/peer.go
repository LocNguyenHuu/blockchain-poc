// p2p/peer.go — Represents a single TCP connection to another Go node.
//
// Each Peer wraps a net.Conn with a JSON encoder/decoder for structured messaging.
// The ReadLoop method continuously reads incoming messages and passes them to a handler.
// Send writes a P2P message to the peer (thread-safe via the encoder mutex).

package p2p

import (
	"encoding/json"
	"log"
	"net"
	"sync"
	"time"
)

// MessageType constants for the P2P gossip protocol.
const (
	MsgNewBlock     = "new_block"
	MsgNewTx        = "new_tx"
	MsgRequestChain = "request_chain"
	MsgRespondChain = "respond_chain"
	MsgPing         = "ping"
)

// Message is the JSON envelope for all TCP messages between nodes.
type Message struct {
	Type    string          `json:"type"`
	Payload json.RawMessage `json:"payload"`
}

// Peer represents a connected remote Go node.
type Peer struct {
	conn        net.Conn
	Address     string
	ConnectedAt time.Time
	encoder     *json.Encoder
	mu          sync.Mutex // Protects concurrent writes to encoder
}

// NewPeer wraps a net.Conn in a Peer.
func NewPeer(conn net.Conn, addr string) *Peer {
	return &Peer{
		conn:        conn,
		Address:     addr,
		ConnectedAt: time.Now(),
		encoder:     json.NewEncoder(conn),
	}
}

// Send encodes and writes a P2P message to the peer.
// It is safe to call from multiple goroutines.
func (p *Peer) Send(msgType string, payload interface{}) error {
	payloadBytes, err := json.Marshal(payload)
	if err != nil {
		return err
	}

	msg := Message{
		Type:    msgType,
		Payload: payloadBytes,
	}

	p.mu.Lock()
	defer p.mu.Unlock()
	return p.encoder.Encode(msg)
}

// ReadLoop continuously reads messages from the peer's TCP connection.
// For each message received, it calls the provided handler function.
// ReadLoop blocks until the connection is closed or an error occurs.
func (p *Peer) ReadLoop(onMessage func(msg Message, peer *Peer)) {
	decoder := json.NewDecoder(p.conn)
	defer p.conn.Close()

	for {
		var msg Message
		if err := decoder.Decode(&msg); err != nil {
			log.Printf("p2p: peer %s disconnected: %v", p.Address, err)
			return
		}
		onMessage(msg, p)
	}
}

// Close terminates the peer connection.
func (p *Peer) Close() {
	p.conn.Close()
}
