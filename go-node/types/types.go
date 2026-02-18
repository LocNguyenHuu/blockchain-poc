// types/types.go — Shared data structures for the Go node.
//
// These structs mirror the Rust engine's JSON output exactly.
// The JSON field names use snake_case to match serde's default serialization.
// Any changes here must be reflected in the Rust models and TypeScript interfaces.

package types

// Block represents a single block in the blockchain.
// Fields match the Rust Block struct exactly.
type Block struct {
	Index        uint64        `json:"index"`
	Timestamp    int64         `json:"timestamp"`
	Transactions []Transaction `json:"transactions"`
	PreviousHash string        `json:"previous_hash"`
	Hash         string        `json:"hash"`
	Nonce        uint64        `json:"nonce"`
	Difficulty   uint32        `json:"difficulty"`
}

// Transaction represents a value transfer between two wallets.
type Transaction struct {
	ID        string  `json:"id"`
	From      string  `json:"from"`
	To        string  `json:"to"`
	Amount    float64 `json:"amount"`
	Signature string  `json:"signature"`
	Timestamp int64   `json:"timestamp"`
}

// Wallet holds the public and private key pair for a user's wallet.
// The private key should never be stored server-side; it is returned
// once to the client and must be saved by the user.
type Wallet struct {
	PublicKey  string `json:"public_key"`
	PrivateKey string `json:"private_key"`
}

// ChainResponse is the JSON envelope returned by GET /chain on the Rust engine.
type ChainResponse struct {
	Blocks     []Block `json:"blocks"`
	Length     int     `json:"length"`
	Difficulty uint32  `json:"difficulty"`
}

// ChainLengthResponse is returned by GET /chain/length.
type ChainLengthResponse struct {
	Length  int    `json:"length"`
	TipHash string `json:"tip_hash"`
}

// ValidateResponse is returned by block/chain validation endpoints.
type ValidateResponse struct {
	Valid bool   `json:"valid"`
	Error string `json:"error,omitempty"`
}

// ReplaceChainResponse is returned by POST /chain/replace.
type ReplaceChainResponse struct {
	Replaced bool `json:"replaced"`
	Length   int  `json:"length"`
}

// WebSocketEvent is the envelope for all events pushed to frontend clients.
// The Data field holds the event-specific payload.
type WebSocketEvent struct {
	Type string      `json:"type"`
	Data interface{} `json:"data"`
}

// P2PMessage is the envelope for all TCP gossip messages between Go nodes.
type P2PMessage struct {
	Type    string      `json:"type"`
	Payload interface{} `json:"payload"`
}

// RespondChainPayload is the payload for "respond_chain" P2P messages.
type RespondChainPayload struct {
	Blocks []Block `json:"blocks"`
}

// PeerInfo holds display info about a connected peer.
type PeerInfo struct {
	Address     string `json:"address"`
	ConnectedAt string `json:"connected_at"`
}
