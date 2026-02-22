// api.rs — All Axum route handlers for the Rust mining engine.
//
// These endpoints are called only by the Go node — they are not exposed
// directly to the frontend. The handlers are intentionally thin:
// they parse requests, delegate to chain/miner/crypto modules, and
// serialize responses. All heavy logic lives elsewhere.
//
// Endpoints:
//   GET  /chain              — full chain as JSON
//   GET  /chain/length       — current length and tip hash
//   POST /chain/validate     — validate an external chain
//   POST /chain/replace      — replace chain if incoming is longer and valid
//   POST /blocks/mine        — mine a new block with given transactions
//   POST /blocks/validate    — validate a single block
//   POST /wallet/generate    — generate a new Ed25519 keypair
//   POST /wallet/sign        — sign a message with a private key
//   POST /wallet/verify      — verify a signature
//   GET  /state              — full world state (balances + contracts)
//   GET  /state/balance/:addr — single account balance

use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::task;
use tracing::info;

use crate::chain::SharedChain;
use crate::crypto;
use crate::error::AppError;
use crate::executor;
use crate::miner::mine_block;
use crate::models::{Block, Transaction};
use crate::state::SharedState;
use crate::vm;

/// Combined application state: (chain, world_state).
/// Both are Arc<RwLock<T>> so they can be shared across handlers.
pub type AppState = (SharedChain, SharedState);

// ── GET /chain ──────────────────────────────────────────────────────────────

/// Returns the full blockchain as JSON, including block count and difficulty.
pub async fn get_chain(State((chain, _)): State<AppState>) -> Result<Json<Value>, AppError> {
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
pub async fn get_chain_length(
    State((chain, _)): State<AppState>,
) -> Result<Json<Value>, AppError> {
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
/// Also rebuilds the world state by replaying all transactions in the new chain.
pub async fn replace_chain(
    State((chain, world_state)): State<AppState>,
    Json(req): Json<ReplaceChainRequest>,
) -> Result<Json<Value>, AppError> {
    let mut chain = chain.write().unwrap();
    let replaced = chain.replace_if_longer(req.blocks);

    if replaced {
        info!(length = chain.blocks.len(), "Chain replaced with longer chain");

        // Rebuild world state from scratch by replaying all blocks
        let mut state = world_state.write().unwrap();
        *state = crate::state::WorldState::new();
        for block in &chain.blocks[1..] {
            // Use "coinbase" as miner for replayed blocks since we don't
            // track the original miner address in the block itself
            executor::apply_block(&mut state, block, "coinbase");
        }
        info!("World state rebuilt after chain replacement");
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
    /// Address to receive the mining reward (defaults to "coinbase")
    #[serde(default = "default_miner")]
    pub miner_address: String,
}

/// Returns the default miner address when none is specified.
fn default_miner() -> String {
    "coinbase".to_string()
}

/// Mines a new block on top of the current chain tip.
///
/// This runs the PoW search in a blocking thread pool (`spawn_blocking`)
/// so the async executor is not stalled during mining. The mined block
/// is appended to the chain, transactions are applied to the world state,
/// and the block with receipts is returned to the caller.
pub async fn mine_block_handler(
    State((chain, world_state)): State<AppState>,
    Json(req): Json<MineRequest>,
) -> Result<Json<Value>, AppError> {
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
    let miner_address = req.miner_address;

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

    // Apply transactions to the world state and collect receipts
    let receipts = {
        let mut state = world_state.write().unwrap();
        executor::apply_block(&mut state, &block, &miner_address)
    };

    info!(index = block.index, hash = &block.hash[..12], "New block added to chain");

    Ok(Json(json!({
        "block": block,
        "receipts": receipts,
    })))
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

// ── GET /state ───────────────────────────────────────────────────────────────

/// Returns the full world state: all account balances and deployed contracts.
pub async fn get_state(State((_, world_state)): State<AppState>) -> Result<Json<Value>, AppError> {
    let state = world_state.read().unwrap();
    Ok(Json(json!({
        "balances": state.balances,
        "contracts": state.contracts,
    })))
}

// ── GET /state/balance/:address ──────────────────────────────────────────────

/// Returns the token balance for a single account address.
pub async fn get_balance(
    State((_, world_state)): State<AppState>,
    Path(address): Path<String>,
) -> Result<Json<Value>, AppError> {
    let state = world_state.read().unwrap();
    let balance = state.get_balance(&address);
    Ok(Json(json!({
        "address": address,
        "balance": balance,
    })))
}

// ── GET /state/contract/:address ─────────────────────────────────────────────

/// Returns details about a deployed contract: code, deployer, storage, and balance.
pub async fn get_contract(
    State((_, world_state)): State<AppState>,
    Path(address): Path<String>,
) -> Result<Json<Value>, AppError> {
    let state = world_state.read().unwrap();
    match state.get_contract(&address) {
        Some(contract) => {
            let balance = state.get_balance(&address);
            Ok(Json(json!({
                "address": address,
                "code": contract.code,
                "deployer": contract.deployer,
                "storage": contract.storage,
                "balance": balance,
            })))
        }
        None => Err(AppError::ContractNotFound(address)),
    }
}

// ── POST /contracts/execute ─────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct ExecuteRequest {
    /// Contract address to execute (loads code from state)
    pub address: String,
    /// Simulated caller address
    #[serde(default = "default_miner")]
    pub caller: String,
    /// Simulated token amount sent (in hundredths)
    #[serde(default)]
    pub call_value: i64,
    /// Gas limit for execution
    #[serde(default = "default_gas_limit")]
    pub gas_limit: u64,
}

/// Returns a default gas limit for dry-run executions.
fn default_gas_limit() -> u64 {
    10_000
}

/// Dry-run a contract without persisting state changes.
///
/// Loads the contract from WorldState, executes it in the VM, and returns
/// the execution result (trace, storage changes, return stack). No state
/// is modified — this is useful for previewing what a call would do.
pub async fn execute_contract_handler(
    State((_, world_state)): State<AppState>,
    Json(req): Json<ExecuteRequest>,
) -> Result<Json<Value>, AppError> {
    let state = world_state.read().unwrap();

    // Load the contract
    let contract = state
        .get_contract(&req.address)
        .ok_or_else(|| AppError::ContractNotFound(req.address.clone()))?
        .clone();

    // Parse the contract code
    let program = vm::parse_program(&contract.code)
        .map_err(|e| AppError::VmError(format!("Invalid contract code: {}", e)))?;

    // Build execution context
    let ctx = vm::ExecutionContext {
        caller: req.caller,
        call_value: req.call_value,
        contract_balance: state.get_balance(&req.address),
        contract_address: req.address.clone(),
    };

    // Execute the contract (read-only — state not persisted)
    let result = vm::execute_contract(&program, &contract.storage, req.gas_limit, &ctx);

    Ok(Json(json!({
        "success": result.success,
        "gas_used": result.gas_used,
        "return_stack": result.return_stack,
        "storage_updates": result.storage_updates,
        "transfers": result.transfers,
        "error": result.error,
        "trace": result.trace,
    })))
}

// ── POST /vm/parse ───────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct ParseRequest {
    pub code: String,
}

/// Validates assembly source code without executing it.
///
/// Returns the number of opcodes and estimated gas cost if valid,
/// or an error message if the code has syntax errors.
pub async fn parse_program_handler(
    Json(req): Json<ParseRequest>,
) -> Result<Json<Value>, AppError> {
    match vm::parse_program(&req.code) {
        Ok(program) => {
            let estimated_gas = vm::parser::estimate_gas(&program);
            Ok(Json(json!({
                "valid": true,
                "opcode_count": program.len(),
                "estimated_gas": estimated_gas,
                "error": null,
            })))
        }
        Err(e) => Ok(Json(json!({
            "valid": false,
            "opcode_count": 0,
            "estimated_gas": 0,
            "error": e,
        }))),
    }
}
