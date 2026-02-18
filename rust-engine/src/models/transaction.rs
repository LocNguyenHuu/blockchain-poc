// models/transaction.rs — Defines the Transaction struct.
// A transaction represents a transfer of value between two wallets.
// The signature field holds an Ed25519 signature over the transaction content,
// proving the sender authorized the transfer.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    /// Unique identifier for this transaction (UUID v4)
    pub id: String,
    /// Sender's public key as a hex string
    pub from: String,
    /// Recipient's public key as a hex string
    pub to: String,
    /// Amount being transferred (no currency unit in this POC)
    pub amount: f64,
    /// Ed25519 signature of the transaction content, hex-encoded
    pub signature: String,
    /// Unix timestamp when this transaction was created
    pub timestamp: i64,
}
