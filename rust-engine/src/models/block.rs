// models/block.rs — Defines the Block struct and SHA-256 hashing.
// A block is the fundamental unit of the blockchain. Each block references
// the previous block's hash, forming an immutable linked chain.
// The hash is computed over all block fields to detect tampering.

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::Transaction;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    /// Position of this block in the chain (0-indexed; 0 is genesis)
    pub index: u64,
    /// Unix timestamp (seconds) when this block was mined
    pub timestamp: i64,
    /// All transactions included in this block
    pub transactions: Vec<Transaction>,
    /// SHA-256 hash of the previous block (all zeros for genesis)
    pub previous_hash: String,
    /// SHA-256 hash of this block's contents — must satisfy the difficulty target
    pub hash: String,
    /// The number that was incremented until a valid hash was found (Proof of Work)
    pub nonce: u64,
    /// Number of leading zero hex characters required in the hash
    pub difficulty: u32,
}

impl Block {
    /// Computes the SHA-256 hash of this block's contents.
    ///
    /// The hash input is a pipe-delimited string of all fields. Transactions
    /// are serialized to JSON in their natural order. The nonce is included so
    /// the miner can iterate through nonce values until the hash meets the
    /// difficulty target.
    pub fn calculate_hash(&self) -> String {
        // Serialize transactions to JSON for stable, deterministic encoding
        let txns_json = serde_json::to_string(&self.transactions)
            .unwrap_or_else(|_| "[]".to_string());

        let input = format!(
            "{}|{}|{}|{}|{}",
            self.index,
            self.timestamp,
            self.previous_hash,
            txns_json,
            self.nonce
        );

        let mut hasher = Sha256::new();
        hasher.update(input.as_bytes());
        let result = hasher.finalize();
        hex::encode(result)
    }

    /// Returns true if this block's stored hash matches a freshly computed hash.
    ///
    /// Used during chain validation to detect any tampering with block contents.
    pub fn is_hash_valid(&self) -> bool {
        self.hash == self.calculate_hash()
    }

    /// Returns true if this block's hash meets the difficulty target.
    ///
    /// The target is `difficulty` leading zero characters in the hex hash string.
    /// For example, difficulty 4 requires a hash starting with "0000".
    pub fn meets_difficulty(&self) -> bool {
        let target = "0".repeat(self.difficulty as usize);
        self.hash.starts_with(&target)
    }
}

/// Creates the genesis block — the first block in any new chain.
///
/// The genesis block has index 0, no transactions, and a previous_hash of
/// all zeros. Its hash is pre-computed with nonce 0 and difficulty 1 to
/// avoid running the full miner on startup.
pub fn genesis_block() -> Block {
    let mut block = Block {
        index: 0,
        timestamp: Utc::now().timestamp(),
        transactions: vec![],
        previous_hash: "0".repeat(64),
        hash: String::new(),
        nonce: 0,
        difficulty: 1,
    };
    // Compute the hash for the genesis block (no PoW needed — difficulty 1 is trivial)
    block.hash = block.calculate_hash();
    block
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_deterministic() {
        let block = genesis_block();
        // Re-computing the hash of the same block must always produce the same result
        assert_eq!(block.hash, block.calculate_hash());
    }

    #[test]
    fn tampered_block_fails_validation() {
        let mut block = genesis_block();
        block.hash = block.calculate_hash();
        // Modifying a field without recomputing the hash should invalidate it
        block.index = 99;
        assert!(!block.is_hash_valid());
    }
}
