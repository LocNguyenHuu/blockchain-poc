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

// Transaction represents a value transfer, contract deployment, or contract call.
type Transaction struct {
	ID        string  `json:"id"`
	From      string  `json:"from"`
	To        string  `json:"to"`
	Amount    float64 `json:"amount"`
	Signature string  `json:"signature"`
	Timestamp int64   `json:"timestamp"`
	// Smart contract fields (optional — omitted for plain transfers)
	TxType   string `json:"tx_type,omitempty"`
	Data     string `json:"data,omitempty"`
	GasLimit uint64 `json:"gas_limit,omitempty"`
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

// MineResponse is returned by POST /blocks/mine on the Rust engine.
// It includes the mined block and receipts for each transaction.
type MineResponse struct {
	Block    Block                `json:"block"`
	Receipts []TransactionReceipt `json:"receipts"`
}

// TransactionReceipt records the result of applying a single transaction.
type TransactionReceipt struct {
	TxID            string   `json:"tx_id"`
	Success         bool     `json:"success"`
	GasUsed         uint64   `json:"gas_used"`
	Error           *string  `json:"error"`
	ContractAddress *string  `json:"contract_address"`
	Trace           []string `json:"trace"`
}

// StateResponse is returned by GET /state on the Rust engine.
type StateResponse struct {
	Balances  map[string]int64          `json:"balances"`
	Contracts map[string]ContractInfo   `json:"contracts"`
}

// ContractInfo holds a deployed contract's code and storage.
type ContractInfo struct {
	Code     string           `json:"code"`
	Deployer string           `json:"deployer"`
	Storage  map[string]int64 `json:"storage"`
}

// BalanceResponse is returned by GET /state/balance/:address.
type BalanceResponse struct {
	Address string `json:"address"`
	Balance int64  `json:"balance"`
}

// ParseResponse is returned by POST /vm/parse on the Rust engine.
type ParseResponse struct {
	Valid        bool    `json:"valid"`
	OpcodeCount  int     `json:"opcode_count"`
	EstimatedGas uint64  `json:"estimated_gas"`
	Error        *string `json:"error"`
}

// ContractResponse is returned by GET /state/contract/:address.
type ContractResponse struct {
	Address  string           `json:"address"`
	Code     string           `json:"code"`
	Deployer string           `json:"deployer"`
	Storage  map[string]int64 `json:"storage"`
	Balance  int64            `json:"balance"`
}

// ExecuteRequest is the body for POST /contracts/execute.
type ExecuteRequest struct {
	Address   string `json:"address"`
	Caller    string `json:"caller,omitempty"`
	CallValue int64  `json:"call_value,omitempty"`
	GasLimit  uint64 `json:"gas_limit,omitempty"`
}

// ExecutionResult is returned by POST /contracts/execute (dry-run).
type ExecutionResult struct {
	Success        bool              `json:"success"`
	GasUsed        uint64            `json:"gas_used"`
	ReturnStack    []int64           `json:"return_stack"`
	StorageUpdates map[string]int64  `json:"storage_updates"`
	Transfers      [][]interface{}   `json:"transfers"`
	Error          *string           `json:"error"`
	Trace          []string          `json:"trace"`
}
