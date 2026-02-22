// engine/client.go — HTTP client for communicating with the Rust mining engine.
//
// The Go node delegates all cryptographic and mining work to the Rust engine.
// This client wraps those calls in a clean Go API, handling JSON encoding/decoding
// and error wrapping consistently. All methods return typed structs, never raw bytes.

package engine

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"time"

	"blockchain-poc/go-node/types"
)

// Client wraps HTTP calls to the Rust engine.
type Client struct {
	baseURL    string
	httpClient *http.Client
}

// NewClient creates a new engine client pointing at the given base URL.
// The HTTP client has a generous timeout since mining can take a while.
func NewClient(baseURL string) *Client {
	return &Client{
		baseURL: baseURL,
		httpClient: &http.Client{
			Timeout: 5 * time.Minute, // Mining at high difficulty can be slow
		},
	}
}

// GetChain fetches the full blockchain from the Rust engine.
func (c *Client) GetChain() (*types.ChainResponse, error) {
	resp, err := c.httpClient.Get(c.baseURL + "/chain")
	if err != nil {
		return nil, fmt.Errorf("get chain: %w", err)
	}
	defer resp.Body.Close()

	var result types.ChainResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return nil, fmt.Errorf("decode chain response: %w", err)
	}
	return &result, nil
}

// GetChainLength fetches just the chain length and tip hash (more efficient than GetChain).
func (c *Client) GetChainLength() (*types.ChainLengthResponse, error) {
	resp, err := c.httpClient.Get(c.baseURL + "/chain/length")
	if err != nil {
		return nil, fmt.Errorf("get chain length: %w", err)
	}
	defer resp.Body.Close()

	var result types.ChainLengthResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return nil, fmt.Errorf("decode chain length response: %w", err)
	}
	return &result, nil
}

// MineBlock asks the Rust engine to mine a new block with the given transactions.
// This call blocks until mining completes, which may take seconds or minutes
// depending on the current difficulty. The minerAddress receives the mining reward.
func (c *Client) MineBlock(txns []types.Transaction, difficulty uint32, minerAddress string) (*types.MineResponse, error) {
	body := map[string]interface{}{
		"transactions":  txns,
		"difficulty":    difficulty,
		"miner_address": minerAddress,
	}
	if txns == nil {
		body["transactions"] = []types.Transaction{} // Always send an array, never null
	}
	if minerAddress == "" {
		body["miner_address"] = "coinbase"
	}

	data, err := json.Marshal(body)
	if err != nil {
		return nil, fmt.Errorf("marshal mine request: %w", err)
	}

	resp, err := c.httpClient.Post(c.baseURL+"/blocks/mine", "application/json", bytes.NewReader(data))
	if err != nil {
		return nil, fmt.Errorf("mine block: %w", err)
	}
	defer resp.Body.Close()

	if resp.StatusCode != http.StatusOK {
		bodyBytes, _ := io.ReadAll(resp.Body)
		return nil, fmt.Errorf("mine block failed (status %d): %s", resp.StatusCode, string(bodyBytes))
	}

	var result types.MineResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return nil, fmt.Errorf("decode mine response: %w", err)
	}
	return &result, nil
}

// ValidateChain asks the Rust engine to validate a chain received from a peer.
// Returns true if the chain is valid, false if not.
func (c *Client) ValidateChain(blocks []types.Block) (bool, error) {
	body := map[string]interface{}{"blocks": blocks}
	data, err := json.Marshal(body)
	if err != nil {
		return false, fmt.Errorf("marshal validate chain request: %w", err)
	}

	resp, err := c.httpClient.Post(c.baseURL+"/chain/validate", "application/json", bytes.NewReader(data))
	if err != nil {
		return false, fmt.Errorf("validate chain: %w", err)
	}
	defer resp.Body.Close()

	var result types.ValidateResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return false, fmt.Errorf("decode validate response: %w", err)
	}
	return result.Valid, nil
}

// ReplaceChain asks the Rust engine to replace its chain if the incoming one is longer and valid.
// Returns true if the chain was replaced.
func (c *Client) ReplaceChain(blocks []types.Block) (bool, error) {
	body := map[string]interface{}{"blocks": blocks}
	data, err := json.Marshal(body)
	if err != nil {
		return false, fmt.Errorf("marshal replace chain request: %w", err)
	}

	resp, err := c.httpClient.Post(c.baseURL+"/chain/replace", "application/json", bytes.NewReader(data))
	if err != nil {
		return false, fmt.Errorf("replace chain: %w", err)
	}
	defer resp.Body.Close()

	var result types.ReplaceChainResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return false, fmt.Errorf("decode replace response: %w", err)
	}
	return result.Replaced, nil
}

// GenerateWallet asks the Rust engine to generate a new Ed25519 keypair.
func (c *Client) GenerateWallet() (*types.Wallet, error) {
	resp, err := c.httpClient.Post(c.baseURL+"/wallet/generate", "application/json", nil)
	if err != nil {
		return nil, fmt.Errorf("generate wallet: %w", err)
	}
	defer resp.Body.Close()

	var wallet types.Wallet
	if err := json.NewDecoder(resp.Body).Decode(&wallet); err != nil {
		return nil, fmt.Errorf("decode wallet response: %w", err)
	}
	return &wallet, nil
}

// GetState fetches the full world state (balances and contracts) from the Rust engine.
func (c *Client) GetState() (*types.StateResponse, error) {
	resp, err := c.httpClient.Get(c.baseURL + "/state")
	if err != nil {
		return nil, fmt.Errorf("get state: %w", err)
	}
	defer resp.Body.Close()

	var result types.StateResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return nil, fmt.Errorf("decode state response: %w", err)
	}
	return &result, nil
}

// GetBalance fetches a single account's token balance from the Rust engine.
func (c *Client) GetBalance(address string) (*types.BalanceResponse, error) {
	resp, err := c.httpClient.Get(c.baseURL + "/state/balance/" + address)
	if err != nil {
		return nil, fmt.Errorf("get balance: %w", err)
	}
	defer resp.Body.Close()

	var result types.BalanceResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return nil, fmt.Errorf("decode balance response: %w", err)
	}
	return &result, nil
}

// ParseProgram validates assembly source code without executing it.
func (c *Client) ParseProgram(code string) (*types.ParseResponse, error) {
	body := map[string]string{"code": code}
	data, err := json.Marshal(body)
	if err != nil {
		return nil, fmt.Errorf("marshal parse request: %w", err)
	}

	resp, err := c.httpClient.Post(c.baseURL+"/vm/parse", "application/json", bytes.NewReader(data))
	if err != nil {
		return nil, fmt.Errorf("parse program: %w", err)
	}
	defer resp.Body.Close()

	var result types.ParseResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return nil, fmt.Errorf("decode parse response: %w", err)
	}
	return &result, nil
}

// GetContract fetches details about a deployed contract from the Rust engine.
func (c *Client) GetContract(address string) (*types.ContractResponse, error) {
	resp, err := c.httpClient.Get(c.baseURL + "/state/contract/" + address)
	if err != nil {
		return nil, fmt.Errorf("get contract: %w", err)
	}
	defer resp.Body.Close()

	if resp.StatusCode == http.StatusNotFound || resp.StatusCode == http.StatusInternalServerError {
		bodyBytes, _ := io.ReadAll(resp.Body)
		return nil, fmt.Errorf("contract not found: %s", string(bodyBytes))
	}

	var result types.ContractResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return nil, fmt.Errorf("decode contract response: %w", err)
	}
	return &result, nil
}

// ExecuteContract performs a dry-run contract execution without persisting state changes.
func (c *Client) ExecuteContract(req types.ExecuteRequest) (*types.ExecutionResult, error) {
	data, err := json.Marshal(req)
	if err != nil {
		return nil, fmt.Errorf("marshal execute request: %w", err)
	}

	resp, err := c.httpClient.Post(c.baseURL+"/contracts/execute", "application/json", bytes.NewReader(data))
	if err != nil {
		return nil, fmt.Errorf("execute contract: %w", err)
	}
	defer resp.Body.Close()

	if resp.StatusCode != http.StatusOK {
		bodyBytes, _ := io.ReadAll(resp.Body)
		return nil, fmt.Errorf("execute contract failed (status %d): %s", resp.StatusCode, string(bodyBytes))
	}

	var result types.ExecutionResult
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return nil, fmt.Errorf("decode execution result: %w", err)
	}
	return &result, nil
}

// VerifySignature asks the Rust engine to verify an Ed25519 signature.
func (c *Client) VerifySignature(publicKey, message, signature string) (bool, error) {
	body := map[string]string{
		"public_key": publicKey,
		"message":    message,
		"signature":  signature,
	}
	data, err := json.Marshal(body)
	if err != nil {
		return false, fmt.Errorf("marshal verify request: %w", err)
	}

	resp, err := c.httpClient.Post(c.baseURL+"/wallet/verify", "application/json", bytes.NewReader(data))
	if err != nil {
		return false, fmt.Errorf("verify signature: %w", err)
	}
	defer resp.Body.Close()

	var result types.ValidateResponse
	if err := json.NewDecoder(resp.Body).Decode(&result); err != nil {
		return false, fmt.Errorf("decode verify response: %w", err)
	}
	return result.Valid, nil
}
