// miner.rs — Proof-of-Work mining with parallel search via Rayon.
//
// Mining finds a nonce value such that SHA-256(block_contents) starts with
// `difficulty` leading zero hex characters.
//
// Strategy:
//   The nonce space (u64) is divided into chunks of CHUNK_SIZE.
//   Rayon spawns threads to search each chunk in parallel.
//   An AtomicBool signals when any thread finds a valid nonce so others stop.
//   We also keep a single-threaded version for comparison and testing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use chrono::Utc;
use rayon::prelude::*;
use tracing::info;

use crate::models::{Block, Transaction};

/// How many nonces each Rayon thread searches at a time.
const CHUNK_SIZE: u64 = 100_000;

/// Mines a new block using parallel nonce search via Rayon.
///
/// The nonce space is split into chunks and searched across all available CPU
/// threads. Once any thread finds a valid hash, an AtomicBool signals the rest
/// to stop. Returns the completed block.
pub fn mine_block(
    transactions: Vec<Transaction>,
    previous_hash: String,
    index: u64,
    difficulty: u32,
) -> Block {
    let target = "0".repeat(difficulty as usize);
    let timestamp = Utc::now().timestamp();

    // Template block — each worker thread clones this and mutates only the nonce
    let template = Block {
        index,
        timestamp,
        transactions,
        previous_hash,
        hash: String::new(),
        nonce: 0,
        difficulty,
    };

    let start = std::time::Instant::now();
    let found = Arc::new(AtomicBool::new(false));

    // Search chunks of nonce values in parallel until we find one
    // that produces a hash satisfying the difficulty target.
    let result = (0u64..)
        .map(|chunk_idx| chunk_idx * CHUNK_SIZE)
        .find_map(|chunk_start| {
            if found.load(Ordering::Relaxed) {
                return Some(None); // Another chunk already found it
            }

            let chunk_end = chunk_start.saturating_add(CHUNK_SIZE);
            let chunk_range: Vec<u64> = (chunk_start..chunk_end).collect();

            // Rayon parallel search within this chunk
            let winner = chunk_range.par_iter().find_map_any(|&nonce| {
                if found.load(Ordering::Relaxed) {
                    return None; // Early exit
                }

                let mut block = template.clone();
                block.nonce = nonce;
                block.hash = block.calculate_hash();

                if block.hash.starts_with(&target) {
                    found.store(true, Ordering::Relaxed);
                    Some(block)
                } else {
                    None
                }
            });

            winner.map(Some)
        })
        .flatten();

    let block = result.expect("Mining should always find a nonce eventually");
    let elapsed = start.elapsed();

    info!(
        index = block.index,
        nonce = block.nonce,
        hash = &block.hash[..12],
        difficulty,
        elapsed_ms = elapsed.as_millis(),
        threads = rayon::current_num_threads(),
        "Block mined (parallel)"
    );

    block
}

/// Single-threaded mining — kept for comparison and low-difficulty tests.
///
/// Useful for understanding the baseline performance before parallelism.
#[allow(dead_code)]
pub fn mine_block_single_threaded(
    transactions: Vec<Transaction>,
    previous_hash: String,
    index: u64,
    difficulty: u32,
) -> Block {
    let target = "0".repeat(difficulty as usize);
    let timestamp = Utc::now().timestamp();

    let mut block = Block {
        index,
        timestamp,
        transactions,
        previous_hash,
        hash: String::new(),
        nonce: 0,
        difficulty,
    };

    let start = std::time::Instant::now();

    loop {
        block.hash = block.calculate_hash();
        if block.hash.starts_with(&target) {
            break;
        }
        block.nonce += 1;
    }

    let elapsed = start.elapsed();
    info!(
        index = block.index,
        nonce = block.nonce,
        elapsed_ms = elapsed.as_millis(),
        "Block mined (single-threaded)"
    );

    block
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mined_block_meets_difficulty() {
        let block = mine_block(vec![], "0".repeat(64), 1, 2);
        assert!(block.hash.starts_with("00"), "Hash should start with '00' for difficulty 2");
        assert!(block.is_hash_valid(), "Mined block hash should be valid");
    }

    #[test]
    fn parallel_and_single_threaded_produce_valid_blocks() {
        let prev = "0".repeat(64);
        let parallel = mine_block(vec![], prev.clone(), 1, 2);
        let single = mine_block_single_threaded(vec![], prev, 2, 2);
        assert!(parallel.is_hash_valid());
        assert!(single.is_hash_valid());
        assert!(parallel.meets_difficulty());
        assert!(single.meets_difficulty());
    }
}
