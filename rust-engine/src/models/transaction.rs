// models/transaction.rs — Defines the Transaction struct.
// A transaction represents a transfer of value between two wallets,
// a smart contract deployment, or a contract call.
// The signature field holds an Ed25519 signature over the transaction content,
// proving the sender authorized the transfer.

use serde::{Deserialize, Serialize};

/// Returns the default transaction type ("transfer") for serde deserialization.
fn default_tx_type() -> String {
    "transfer".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    /// Unique identifier for this transaction (UUID v4)
    pub id: String,
    /// Sender's public key as a hex string
    pub from: String,
    /// Recipient's public key as a hex string (or contract address for "call")
    pub to: String,
    /// Amount being transferred (no currency unit in this POC)
    pub amount: f64,
    /// Ed25519 signature of the transaction content, hex-encoded
    pub signature: String,
    /// Unix timestamp when this transaction was created
    pub timestamp: i64,

    // ── Smart contract fields (backwards-compatible defaults) ──

    /// Transaction type: "transfer" (default), "deploy", or "call"
    #[serde(default = "default_tx_type")]
    pub tx_type: String,
    /// For "deploy": assembly source code. For "call": reserved for future use.
    #[serde(default)]
    pub data: String,
    /// Maximum gas units this transaction may consume (0 = no VM execution)
    #[serde(default)]
    pub gas_limit: u64,
}
