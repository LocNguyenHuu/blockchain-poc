// api.rs — All Axum route handlers for the Rust mining engine.
//
// These endpoints are called only by the Go node — they are not exposed
// directly to the frontend. The handlers are intentionally thin:
// they parse requests, delegate to chain/miner/crypto modules, and
// serialize responses. All heavy logic lives elsewhere.
//
// Endpoints:
//   GET  /chain           — full chain as JSON
//   GET  /chain/length    — current length and tip hash
//   POST /chain/validate  — validate an external chain
//   POST /chain/replace   — replace chain if incoming is longer and valid
//   POST /blocks/mine     — mine a new block with given transactions
//   POST /blocks/validate — validate a single block
//   POST /wallet/generate — generate a new Ed25519 keypair
//   POST /wallet/sign     — sign a message with a private key
//   POST /wallet/verify   — verify a signature

use axum::{
    extract::State,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::task;
use tracing::info;

use crate::chain::SharedChain;
use crate::crypto;
use crate::error::AppError;
use crate::miner::mine_block;
use crate::models::{Block, Transaction};

// ── GET /chain ──────────────────────────────────────────────────────────────

/// Returns the full blockchain as JSON, including block count and difficulty.
pub async fn get_chain(State(chain): State<SharedChain>) -> Result<Json<Value>, AppError> {
    let chain = chain.read().unwrap();
    Ok(Json(json!({
        "blocks": chain.blocks,
        "length": chain.blocks.len(),
        "difficulty": chain.difficulty,
    })))
}

// ── GET /chain/length ────────────────────────────────────────────────────────

/// Returns just the chain length and the tip block's hash.
/// Useful for quick comparison without transferring the full chain.
pub async fn get_chain_length(State(chain): State<SharedChain>) -> Result<Json<Value>, AppError> {
    let chain = chain.read().unwrap();
    let tip_hash = chain
        .latest_block()
        .map(|b| b.hash.clone())
        .unwrap_or_else(|| "none".to_string());

    Ok(Json(json!({
        "length": chain.blocks.len(),
        "tip_hash": tip_hash,
    })))
}

// ── POST /chain/validate ─────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct ValidateChainRequest {
    pub blocks: Vec<Block>,
}

/// Validates an externally provided chain without modifying local state.
/// Returns `{ "valid": true }` or `{ "valid": false, "error": "reason" }`.
pub async fn validate_chain(
    Json(req): Json<ValidateChainRequest>,
) -> Result<Json<Value>, AppError> {
    use crate::chain::Chain;

    // Create a temporary Chain to run validation logic
    let temp_chain = Chain {
        blocks: req.blocks,
        difficulty: 0, // difficulty check is per-block, not global
    };

    if temp_chain.is_valid() {
        Ok(Json(json!({ "valid": true })))
    } else {
        Ok(Json(json!({ "valid": false, "error": "Chain failed integrity checks" })))
    }
}

// ── POST /chain/replace ──────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct ReplaceChainRequest {
    pub blocks: Vec<Block>,
}

/// Replaces the local chain with the incoming chain if it is longer and valid.
/// This implements the core longest-chain consensus rule.
pub async fn replace_chain(
    State(chain): State<SharedChain>,
    Json(req): Json<ReplaceChainRequest>,
) -> Result<Json<Value>, AppError> {
    let mut chain = chain.write().unwrap();
    let replaced = chain.replace_if_longer(req.blocks);

    if replaced {
        info!(length = chain.blocks.len(), "Chain replaced with longer chain");
    }

    Ok(Json(json!({
        "replaced": replaced,
        "length": chain.blocks.len(),
    })))
}

// ── POST /blocks/mine ────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct MineRequest {
    pub transactions: Vec<Transaction>,
    pub difficulty: u32,
}

/// Mines a new block on top of the current chain tip.
///
/// This runs the PoW search in a blocking thread pool (`spawn_blocking`)
/// so the async executor is not stalled during mining. The mined block
/// is appended to the chain and returned to the caller.
pub async fn mine_block_handler(
    State(chain): State<SharedChain>,
    Json(req): Json<MineRequest>,
) -> Result<Json<Block>, AppError> {
    // Capture what we need from the chain before releasing the lock
    let (previous_hash, next_index) = {
        let chain = chain.read().unwrap();
        let tip = chain.latest_block().ok_or_else(|| {
            AppError::InvalidBlock("Chain has no blocks".to_string())
        })?;
        (tip.hash.clone(), tip.index + 1)
    };

    let transactions = req.transactions;
    let difficulty = req.difficulty;

    // Run PoW in a dedicated thread so the async runtime stays responsive
    let block = task::spawn_blocking(move || {
        mine_block(transactions, previous_hash, next_index, difficulty)
    })
    .await
    .map_err(|e| AppError::InvalidBlock(format!("Mining task failed: {}", e)))?;

    // Append the mined block to the chain
    {
        let mut chain = chain.write().unwrap();
        chain.add_block(block.clone())?;
    }

    info!(index = block.index, hash = &block.hash[..12], "New block added to chain");
    Ok(Json(block))
}

// ── POST /blocks/validate ────────────────────────────────────────────────────

/// Validates a single block: checks that its hash is correct and meets difficulty.
/// Does not check chain linkage — use /chain/validate for that.
pub async fn validate_block(
    Json(block): Json<Block>,
) -> Result<Json<Value>, AppError> {
    if !block.is_hash_valid() {
        return Ok(Json(json!({ "valid": false, "error": "Hash does not match block contents" })));
    }
    if !block.meets_difficulty() {
        return Ok(Json(json!({ "valid": false, "error": "Hash does not meet difficulty target" })));
    }
    Ok(Json(json!({ "valid": true })))
}

// ── POST /wallet/generate ────────────────────────────────────────────────────

/// Generates a new Ed25519 keypair and returns it as hex strings.
/// The caller should store the private key securely — it is not kept server-side.
pub async fn generate_wallet() -> Result<Json<Value>, AppError> {
    let (public_key, private_key) = crypto::generate_keypair();
    Ok(Json(json!({
        "public_key": public_key,
        "private_key": private_key,
    })))
}

// ── POST /wallet/sign ────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct SignRequest {
    pub private_key: String,
    pub message: String,
}

/// Signs a message using the provided private key.
/// Returns the Ed25519 signature as a hex string.
pub async fn sign_message(Json(req): Json<SignRequest>) -> Result<Json<Value>, AppError> {
    let signature = crypto::sign(&req.private_key, &req.message)?;
    Ok(Json(json!({ "signature": signature })))
}

// ── POST /wallet/verify ──────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct VerifyRequest {
    pub public_key: String,
    pub message: String,
    pub signature: String,
}

/// Verifies an Ed25519 signature against a message and public key.
pub async fn verify_signature(Json(req): Json<VerifyRequest>) -> Result<Json<Value>, AppError> {
    let valid = crypto::verify(&req.public_key, &req.message, &req.signature)?;
    Ok(Json(json!({ "valid": valid })))
}
