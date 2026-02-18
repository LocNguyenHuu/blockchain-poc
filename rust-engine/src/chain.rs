// chain.rs — The blockchain state: an ordered list of validated blocks.
//
// The Chain is the single source of truth for the mining engine.
// It is wrapped in Arc<RwLock<Chain>> so it can be safely shared across
// Axum handler threads without data races.
//
// Validation rules enforced here:
//   1. Each block's stored hash must match a freshly computed hash.
//   2. Each block's previous_hash must equal the prior block's hash.
//   3. Each block's hash must meet the difficulty target.

use std::sync::{Arc, RwLock};

use crate::error::AppError;
use crate::models::{block::genesis_block, Block};

/// Thread-safe, shared reference to the chain state.
/// Handlers receive this via Axum's State extractor.
pub type SharedChain = Arc<RwLock<Chain>>;

pub struct Chain {
    /// Ordered list of blocks, index 0 is genesis
    pub blocks: Vec<Block>,
    /// Current PoW difficulty (number of required leading zero hex chars)
    pub difficulty: u32,
}

impl Chain {
    /// Creates a new chain initialized with a genesis block.
    pub fn new(difficulty: u32) -> Self {
        let genesis = genesis_block();
        Chain {
            blocks: vec![genesis],
            difficulty,
        }
    }

    /// Returns the most recently added block, or None if the chain is empty.
    ///
    /// In practice the chain always has at least a genesis block,
    /// so this will almost never return None.
    pub fn latest_block(&self) -> Option<&Block> {
        self.blocks.last()
    }

    /// Validates a proposed block and appends it to the chain if valid.
    ///
    /// Checks performed:
    /// - The block's hash is correctly computed from its contents.
    /// - The block's previous_hash matches the current chain tip's hash.
    /// - The block's hash satisfies the current difficulty target.
    pub fn add_block(&mut self, block: Block) -> Result<(), AppError> {
        // Ensure the block's hash field is actually correct
        if !block.is_hash_valid() {
            return Err(AppError::InvalidBlock(
                "Block hash does not match computed hash".to_string(),
            ));
        }

        // Ensure the block links to the current chain tip
        if let Some(tip) = self.latest_block() {
            if block.previous_hash != tip.hash {
                return Err(AppError::InvalidBlock(format!(
                    "previous_hash '{}' does not match tip hash '{}'",
                    &block.previous_hash[..8],
                    &tip.hash[..8]
                )));
            }
        }

        // Ensure the block's hash meets the difficulty target
        if !block.meets_difficulty() {
            return Err(AppError::InvalidBlock(format!(
                "Block hash does not meet difficulty {} target",
                block.difficulty
            )));
        }

        self.blocks.push(block);
        Ok(())
    }

    /// Validates the entire chain from genesis to tip.
    ///
    /// Returns true if every block is internally consistent and each block
    /// correctly references its predecessor. Used when evaluating chains
    /// received from peers.
    pub fn is_valid(&self) -> bool {
        for i in 1..self.blocks.len() {
            let current = &self.blocks[i];
            let previous = &self.blocks[i - 1];

            // Each block's hash must be correctly computed
            if !current.is_hash_valid() {
                return false;
            }

            // Each block must link to the previous block
            if current.previous_hash != previous.hash {
                return false;
            }

            // Each block's hash must meet its stated difficulty
            if !current.meets_difficulty() {
                return false;
            }
        }

        // Also validate the genesis block's own hash
        if let Some(genesis) = self.blocks.first() {
            if !genesis.is_hash_valid() {
                return false;
            }
        }

        true
    }

    /// Replaces the current chain with the given blocks if they form a longer valid chain.
    ///
    /// Returns true if the chain was replaced, false if not (incoming chain was not
    /// longer or was invalid). This is the consensus rule: longest valid chain wins.
    pub fn replace_if_longer(&mut self, incoming: Vec<Block>) -> bool {
        if incoming.len() <= self.blocks.len() {
            return false;
        }

        // Validate the incoming chain before accepting it
        let candidate = Chain {
            blocks: incoming.clone(),
            difficulty: self.difficulty,
        };
        if !candidate.is_valid() {
            return false;
        }

        self.blocks = incoming;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::miner::mine_block;

    #[test]
    fn chain_starts_with_genesis() {
        let chain = Chain::new(2);
        assert_eq!(chain.blocks.len(), 1);
        assert_eq!(chain.blocks[0].index, 0);
    }

    #[test]
    fn chain_is_valid_after_mining() {
        let mut chain = Chain::new(2);
        let tip = chain.latest_block().unwrap().clone();
        let block = mine_block(vec![], tip.hash.clone(), tip.index + 1, 2);
        chain.add_block(block).unwrap();
        assert!(chain.is_valid());
    }

    #[test]
    fn chain_rejects_tampered_block() {
        let mut chain = Chain::new(2);
        let tip = chain.latest_block().unwrap().clone();
        let mut block = mine_block(vec![], tip.hash.clone(), tip.index + 1, 2);
        // Tamper with the block after mining
        block.index = 99;
        let result = chain.add_block(block);
        assert!(result.is_err());
    }
}
