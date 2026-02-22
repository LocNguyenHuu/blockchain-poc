// executor.rs — Applies all transactions in a block to the WorldState.
//
// When a block is mined or received, this module processes each transaction
// in order: crediting mining rewards, debiting/crediting transfers, and
// (in future sprints) deploying and calling smart contracts.
//
// If an individual transaction fails (e.g., insufficient balance), it is
// skipped and recorded as failed in the receipt — other transactions in the
// same block still execute. This mirrors how Ethereum handles blocks.

use serde::{Deserialize, Serialize};
use tracing::info;

use crate::models::{Block, Transaction};
use crate::state::WorldState;

/// Receipt for a single transaction's execution.
///
/// Every transaction in a block gets a receipt recording whether it succeeded,
/// how much gas it consumed, and any error message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionReceipt {
    /// The transaction's unique ID
    pub tx_id: String,
    /// Whether the transaction executed successfully
    pub success: bool,
    /// Gas consumed during execution (0 for plain transfers)
    pub gas_used: u64,
    /// Error message if the transaction failed
    pub error: Option<String>,
    /// For deploy transactions, the newly created contract address
    pub contract_address: Option<String>,
    /// VM execution trace (empty for plain transfers)
    pub trace: Vec<String>,
}

/// Applies all transactions in a block to the world state.
///
/// Processing order:
///   1. Credit mining reward to the miner address
///   2. For each transaction, in block order:
///      - "transfer": debit sender, credit recipient
///      - "deploy": (Sprint 5C) deploy contract bytecode
///      - "call": (Sprint 5C) execute contract
///
/// Returns a receipt for each transaction.
pub fn apply_block(
    state: &mut WorldState,
    block: &Block,
    miner_address: &str,
) -> Vec<TransactionReceipt> {
    let mut receipts = Vec::new();

    // Credit mining reward to the miner
    state.credit(miner_address, state.mining_reward);
    info!(
        miner = miner_address,
        reward = state.mining_reward,
        block_index = block.index,
        "Mining reward credited"
    );

    // Apply each transaction in order
    for tx in &block.transactions {
        let receipt = apply_transaction(state, tx);
        info!(
            tx_id = %tx.id,
            success = receipt.success,
            gas = receipt.gas_used,
            "Transaction applied"
        );
        receipts.push(receipt);
    }

    receipts
}

/// Routes a transaction to the appropriate handler based on its type.
fn apply_transaction(state: &mut WorldState, tx: &Transaction) -> TransactionReceipt {
    match tx.tx_type.as_str() {
        "deploy" => apply_deploy(state, tx),
        "call" => apply_call(state, tx),
        _ => apply_transfer(state, tx), // "transfer" or any unrecognized type
    }
}

/// Processes a plain token transfer: debit sender, credit recipient.
fn apply_transfer(state: &mut WorldState, tx: &Transaction) -> TransactionReceipt {
    let amount = (tx.amount * 100.0) as i64;

    // Skip zero-amount transfers (no-ops)
    if amount <= 0 {
        return TransactionReceipt {
            tx_id: tx.id.clone(),
            success: true,
            gas_used: 0,
            error: None,
            contract_address: None,
            trace: vec![],
        };
    }

    // Debit the sender
    if let Err(e) = state.debit(&tx.from, amount) {
        return TransactionReceipt {
            tx_id: tx.id.clone(),
            success: false,
            gas_used: 0,
            error: Some(e),
            contract_address: None,
            trace: vec![],
        };
    }

    // Credit the recipient
    state.credit(&tx.to, amount);

    TransactionReceipt {
        tx_id: tx.id.clone(),
        success: true,
        gas_used: 0,
        error: None,
        contract_address: None,
        trace: vec![],
    }
}

/// Processes a contract deployment transaction.
///
/// Steps:
///   1. Validate the assembly code can be parsed
///   2. Register the contract in WorldState (deterministic address)
///   3. If tokens are sent, transfer them from deployer to contract
///   4. If gas_limit > 0, run the deploy code as an initializer
fn apply_deploy(state: &mut WorldState, tx: &Transaction) -> TransactionReceipt {
    // Validate the code can be parsed
    let program = match crate::vm::parse_program(&tx.data) {
        Ok(p) => p,
        Err(e) => {
            return TransactionReceipt {
                tx_id: tx.id.clone(),
                success: false,
                gas_used: 0,
                error: Some(format!("Failed to parse contract: {}", e)),
                contract_address: None,
                trace: vec![],
            };
        }
    };

    // Deploy the contract (registers code + empty storage)
    let address = state.deploy_contract(&tx.from, &tx.id, tx.data.clone());

    // If the transaction includes tokens, transfer them to the contract
    let send_amount = (tx.amount * 100.0) as i64;
    if send_amount > 0 {
        if let Err(e) = state.debit(&tx.from, send_amount) {
            return TransactionReceipt {
                tx_id: tx.id.clone(),
                success: false,
                gas_used: 0,
                error: Some(format!("Cannot fund contract: {}", e)),
                contract_address: Some(address),
                trace: vec![],
            };
        }
        state.credit(&address, send_amount);
    }

    // Run the deploy code as an initializer if gas_limit > 0
    if tx.gas_limit > 0 && !program.is_empty() {
        let ctx = crate::vm::ExecutionContext {
            caller: tx.from.clone(),
            call_value: send_amount,
            contract_balance: state.get_balance(&address),
            contract_address: address.clone(),
        };

        let result =
            crate::vm::execute_contract(&program, &std::collections::HashMap::new(), tx.gas_limit, &ctx);

        if result.success {
            // Apply storage updates from initialization
            if let Some(contract) = state.get_contract_mut(&address) {
                contract.storage = result.storage_updates;
            }
            // Apply any token transfers from the initializer
            for (to, amount) in &result.transfers {
                state.credit(to, *amount);
                let _ = state.debit(&address, *amount);
            }
        }

        return TransactionReceipt {
            tx_id: tx.id.clone(),
            success: result.success,
            gas_used: result.gas_used,
            error: result.error,
            contract_address: Some(address),
            trace: result.trace,
        };
    }

    TransactionReceipt {
        tx_id: tx.id.clone(),
        success: true,
        gas_used: 0,
        error: None,
        contract_address: Some(address),
        trace: vec![],
    }
}

/// Processes a contract call transaction.
///
/// Steps:
///   1. Look up the contract in WorldState (fail if not found)
///   2. Parse the contract's stored code
///   3. If tokens are sent, transfer them from caller to contract
///   4. Execute the contract code in the VM
///   5. On success: apply storage updates and token transfers
///   6. On failure: revert the token transfer
fn apply_call(state: &mut WorldState, tx: &Transaction) -> TransactionReceipt {
    // Look up the contract
    let contract = match state.get_contract(&tx.to) {
        Some(c) => c.clone(), // Clone to avoid borrow issues
        None => {
            return TransactionReceipt {
                tx_id: tx.id.clone(),
                success: false,
                gas_used: 0,
                error: Some(format!("Contract not found: {}", tx.to)),
                contract_address: None,
                trace: vec![],
            };
        }
    };

    // Parse the contract code
    let program = match crate::vm::parse_program(&contract.code) {
        Ok(p) => p,
        Err(e) => {
            return TransactionReceipt {
                tx_id: tx.id.clone(),
                success: false,
                gas_used: 0,
                error: Some(format!("Invalid contract code: {}", e)),
                contract_address: Some(tx.to.clone()),
                trace: vec![],
            };
        }
    };

    // Transfer tokens to the contract if amount > 0
    let send_amount = (tx.amount * 100.0) as i64;
    if send_amount > 0 {
        if let Err(e) = state.debit(&tx.from, send_amount) {
            return TransactionReceipt {
                tx_id: tx.id.clone(),
                success: false,
                gas_used: 0,
                error: Some(format!("Cannot send tokens to contract: {}", e)),
                contract_address: Some(tx.to.clone()),
                trace: vec![],
            };
        }
        state.credit(&tx.to, send_amount);
    }

    let ctx = crate::vm::ExecutionContext {
        caller: tx.from.clone(),
        call_value: send_amount,
        contract_balance: state.get_balance(&tx.to),
        contract_address: tx.to.clone(),
    };

    let result = crate::vm::execute_contract(&program, &contract.storage, tx.gas_limit, &ctx);

    if result.success {
        // Apply storage updates
        if let Some(c) = state.get_contract_mut(&tx.to) {
            c.storage = result.storage_updates;
        }
        // Apply token transfers from the contract
        for (to, amount) in &result.transfers {
            state.credit(to, *amount);
            let _ = state.debit(&tx.to, *amount);
        }
    } else if send_amount > 0 {
        // Revert the token transfer on failure
        let _ = state.debit(&tx.to, send_amount);
        state.credit(&tx.from, send_amount);
    }

    TransactionReceipt {
        tx_id: tx.id.clone(),
        success: result.success,
        gas_used: result.gas_used,
        error: result.error,
        contract_address: Some(tx.to.clone()),
        trace: result.trace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Transaction;

    /// Helper to create a test transaction.
    fn test_tx(from: &str, to: &str, amount: f64) -> Transaction {
        Transaction {
            id: format!("tx-{}-{}", from, to),
            from: from.to_string(),
            to: to.to_string(),
            amount,
            signature: "test-sig".to_string(),
            timestamp: 1700000000,
            tx_type: "transfer".to_string(),
            data: String::new(),
            gas_limit: 0,
        }
    }

    /// Helper to create a test block with the given transactions.
    fn test_block(transactions: Vec<Transaction>) -> Block {
        Block {
            index: 1,
            timestamp: 1700000000,
            transactions,
            previous_hash: "0".repeat(64),
            hash: "abc123".to_string(),
            nonce: 0,
            difficulty: 1,
        }
    }

    #[test]
    fn mining_reward_is_credited() {
        let mut state = WorldState::new();
        let block = test_block(vec![]);
        apply_block(&mut state, &block, "miner1");
        assert_eq!(state.get_balance("miner1"), 5000); // 50.00 tokens
    }

    #[test]
    fn transfer_updates_both_balances() {
        let mut state = WorldState::new();
        state.credit("alice", 2000);

        let tx = test_tx("alice", "bob", 10.0); // 10.0 = 1000 hundredths
        let block = test_block(vec![tx]);
        let receipts = apply_block(&mut state, &block, "miner1");

        assert_eq!(receipts.len(), 1);
        assert!(receipts[0].success);
        // alice: 2000 - 1000 = 1000
        assert_eq!(state.get_balance("alice"), 1000);
        // bob: 0 + 1000 = 1000
        assert_eq!(state.get_balance("bob"), 1000);
    }

    #[test]
    fn transfer_insufficient_balance_fails() {
        let mut state = WorldState::new();
        state.credit("alice", 500); // only 5.00 tokens

        let tx = test_tx("alice", "bob", 10.0); // tries to send 10.00
        let block = test_block(vec![tx]);
        let receipts = apply_block(&mut state, &block, "miner1");

        assert!(!receipts[0].success);
        assert!(receipts[0].error.is_some());
        // alice's balance unchanged
        assert_eq!(state.get_balance("alice"), 500);
        // bob gets nothing
        assert_eq!(state.get_balance("bob"), 0);
    }

    #[test]
    fn multiple_transactions_in_one_block() {
        let mut state = WorldState::new();
        state.credit("alice", 5000);

        let tx1 = test_tx("alice", "bob", 10.0);   // 1000
        let tx2 = test_tx("alice", "carol", 20.0);  // 2000
        let block = test_block(vec![tx1, tx2]);
        let receipts = apply_block(&mut state, &block, "miner1");

        assert!(receipts[0].success);
        assert!(receipts[1].success);
        // alice: 5000 - 1000 - 2000 = 2000
        assert_eq!(state.get_balance("alice"), 2000);
        assert_eq!(state.get_balance("bob"), 1000);
        assert_eq!(state.get_balance("carol"), 2000);
    }

    #[test]
    fn failed_tx_does_not_block_later_txs() {
        let mut state = WorldState::new();
        state.credit("alice", 500); // only 5.00
        state.credit("bob", 3000);

        let tx1 = test_tx("alice", "carol", 100.0); // fails: 10000 > 500
        let tx2 = test_tx("bob", "carol", 10.0);    // succeeds: 1000 <= 3000
        let block = test_block(vec![tx1, tx2]);
        let receipts = apply_block(&mut state, &block, "miner1");

        assert!(!receipts[0].success);
        assert!(receipts[1].success);
        assert_eq!(state.get_balance("carol"), 1000); // only from bob
    }

    /// Helper to create a deploy transaction with contract code.
    fn deploy_tx(from: &str, code: &str, gas_limit: u64, amount: f64) -> Transaction {
        Transaction {
            id: format!("tx-deploy-{}", from),
            from: from.to_string(),
            to: String::new(),
            amount,
            signature: "test-sig".to_string(),
            timestamp: 1700000000,
            tx_type: "deploy".to_string(),
            data: code.to_string(),
            gas_limit,
        }
    }

    /// Helper to create a call transaction targeting a contract address.
    fn call_tx(from: &str, contract: &str, gas_limit: u64, amount: f64) -> Transaction {
        Transaction {
            id: format!("tx-call-{}-{}", from, contract),
            from: from.to_string(),
            to: contract.to_string(),
            amount,
            signature: "test-sig".to_string(),
            timestamp: 1700000000,
            tx_type: "call".to_string(),
            data: String::new(),
            gas_limit,
        }
    }

    #[test]
    fn deploy_registers_contract() {
        let mut state = WorldState::new();
        let code = "PUSH 0\nSSTORE counter\nHALT";
        let tx = deploy_tx("alice", code, 0, 0.0);
        let block = test_block(vec![tx.clone()]);
        let receipts = apply_block(&mut state, &block, "miner1");

        assert!(receipts[0].success);
        assert!(receipts[0].contract_address.is_some());

        // Verify contract is stored
        let addr = receipts[0].contract_address.as_ref().unwrap();
        let contract = state.get_contract(addr).unwrap();
        assert_eq!(contract.code, code);
        assert_eq!(contract.deployer, "alice");
    }

    #[test]
    fn deploy_with_initializer_runs_code() {
        let mut state = WorldState::new();
        let code = "PUSH 42\nSSTORE answer\nHALT";
        let tx = deploy_tx("alice", code, 100, 0.0);
        let block = test_block(vec![tx]);
        let receipts = apply_block(&mut state, &block, "miner1");

        assert!(receipts[0].success);
        let addr = receipts[0].contract_address.as_ref().unwrap();
        let contract = state.get_contract(addr).unwrap();
        // Initializer should have set storage["answer"] = 42
        assert_eq!(contract.storage.get("answer"), Some(&42));
    }

    #[test]
    fn deploy_with_invalid_code_fails() {
        let mut state = WorldState::new();
        let tx = deploy_tx("alice", "INVALID_OPCODE", 0, 0.0);
        let block = test_block(vec![tx]);
        let receipts = apply_block(&mut state, &block, "miner1");

        assert!(!receipts[0].success);
        assert!(receipts[0].error.as_ref().unwrap().contains("parse"));
    }

    #[test]
    fn deploy_with_tokens_funds_contract() {
        let mut state = WorldState::new();
        state.credit("alice", 5000);

        let code = "HALT";
        let tx = deploy_tx("alice", code, 0, 10.0); // send 10.0 = 1000 hundredths
        let block = test_block(vec![tx]);
        let receipts = apply_block(&mut state, &block, "miner1");

        assert!(receipts[0].success);
        let addr = receipts[0].contract_address.as_ref().unwrap();
        // Alice debited 1000, contract credited 1000
        assert_eq!(state.get_balance("alice"), 4000);
        assert_eq!(state.get_balance(addr), 1000);
    }

    #[test]
    fn call_counter_contract_increments() {
        let mut state = WorldState::new();

        // Deploy a counter contract (no initializer — gas_limit 0)
        let code = "SLOAD counter\nPUSH 1\nADD\nSSTORE counter\nHALT";
        let deploy = deploy_tx("alice", code, 0, 0.0);
        let block = test_block(vec![deploy]);
        let receipts = apply_block(&mut state, &block, "miner1");
        let addr = receipts[0].contract_address.clone().unwrap();

        // Call the counter contract once
        let call1 = call_tx("bob", &addr, 100, 0.0);
        let block2 = test_block(vec![call1]);
        let receipts2 = apply_block(&mut state, &block2, "miner1");
        assert!(receipts2[0].success);

        // Storage should show counter = 1
        let contract = state.get_contract(&addr).unwrap();
        assert_eq!(contract.storage.get("counter"), Some(&1));

        // Call again — counter should be 2
        let call2 = call_tx("bob", &addr, 100, 0.0);
        let block3 = test_block(vec![call2]);
        let receipts3 = apply_block(&mut state, &block3, "miner1");
        assert!(receipts3[0].success);

        let contract = state.get_contract(&addr).unwrap();
        assert_eq!(contract.storage.get("counter"), Some(&2));
    }

    #[test]
    fn call_nonexistent_contract_fails() {
        let mut state = WorldState::new();
        let call = call_tx("bob", "nonexistent_address", 100, 0.0);
        let block = test_block(vec![call]);
        let receipts = apply_block(&mut state, &block, "miner1");

        assert!(!receipts[0].success);
        assert!(receipts[0].error.as_ref().unwrap().contains("not found"));
    }

    #[test]
    fn call_with_tokens_reverts_on_failure() {
        let mut state = WorldState::new();
        state.credit("bob", 2000);

        // Deploy a contract that always fails (division by zero)
        let code = "PUSH 1\nPUSH 0\nDIV\nHALT";
        let deploy = deploy_tx("alice", code, 0, 0.0);
        let block = test_block(vec![deploy]);
        let receipts = apply_block(&mut state, &block, "miner1");
        let addr = receipts[0].contract_address.clone().unwrap();

        // Call it with tokens — should revert the token transfer
        let call = call_tx("bob", &addr, 100, 5.0); // 500 hundredths
        let block2 = test_block(vec![call]);
        let receipts2 = apply_block(&mut state, &block2, "miner1");

        assert!(!receipts2[0].success);
        // Bob's balance should be restored
        assert_eq!(state.get_balance("bob"), 2000);
        // Contract should not have received tokens
        assert_eq!(state.get_balance(&addr), 0);
    }
}
