// state.rs — World state: account balances and deployed smart contracts.
//
// The WorldState is kept separate from the Chain to maintain backwards
// compatibility. The chain stores blocks (append-only); the world state
// is the result of replaying every transaction in block order.
//
// Balances are stored as i64 in hundredths (so amount 10.0 becomes 1000)
// to avoid floating-point arithmetic inside the VM stack.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::info;

/// Thread-safe, shared reference to the world state.
/// Handlers receive this alongside SharedChain via Axum's State extractor.
pub type SharedState = Arc<RwLock<WorldState>>;

/// Information about a deployed smart contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractInfo {
    /// The original assembly source code of the contract
    pub code: String,
    /// The address of the account that deployed this contract
    pub deployer: String,
    /// Per-contract key-value storage (string keys, i64 values)
    pub storage: HashMap<String, i64>,
}

/// WorldState tracks all account balances and deployed contracts.
///
/// This is an in-memory representation of "who owns what" and "which contracts
/// exist." It is rebuilt from scratch whenever the chain is replaced (consensus).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldState {
    /// Account balances: public_key_hex -> balance (in hundredths, i64)
    pub balances: HashMap<String, i64>,
    /// Deployed contracts: contract_address -> ContractInfo
    pub contracts: HashMap<String, ContractInfo>,
    /// Mining reward per block (in hundredths — 5000 = 50.00 tokens)
    pub mining_reward: i64,
}

impl WorldState {
    /// Creates a new empty world state with default mining reward of 50.00 tokens.
    pub fn new() -> Self {
        WorldState {
            balances: HashMap::new(),
            contracts: HashMap::new(),
            mining_reward: 5000, // 50.00 tokens
        }
    }

    /// Returns the balance of an account, defaulting to 0 if not found.
    pub fn get_balance(&self, address: &str) -> i64 {
        *self.balances.get(address).unwrap_or(&0)
    }

    /// Credits tokens to an account. Creates the account if it doesn't exist.
    pub fn credit(&mut self, address: &str, amount: i64) {
        let balance = self.balances.entry(address.to_string()).or_insert(0);
        *balance += amount;
    }

    /// Debits tokens from an account. Returns an error if the balance is insufficient.
    pub fn debit(&mut self, address: &str, amount: i64) -> Result<(), String> {
        let balance = self.balances.entry(address.to_string()).or_insert(0);
        if *balance < amount {
            return Err(format!(
                "insufficient balance: have {}, need {}",
                *balance, amount
            ));
        }
        *balance -= amount;
        Ok(())
    }

    /// Registers a new contract and returns its deterministic address.
    ///
    /// The address is SHA-256(deployer + ":" + tx_id), truncated to 40 hex chars.
    /// The contract starts with empty storage and a zero balance.
    pub fn deploy_contract(
        &mut self,
        deployer: &str,
        tx_id: &str,
        code: String,
    ) -> String {
        let address = Self::compute_contract_address(deployer, tx_id);
        let contract = ContractInfo {
            code,
            deployer: deployer.to_string(),
            storage: HashMap::new(),
        };
        self.contracts.insert(address.clone(), contract);
        self.balances.insert(address.clone(), 0);
        info!(contract = %address, deployer = deployer, "Contract deployed");
        address
    }

    /// Computes a deterministic contract address from deployer + tx_id.
    ///
    /// Uses the first 20 bytes (40 hex chars) of SHA-256 for a compact address,
    /// similar to how Ethereum derives contract addresses.
    pub fn compute_contract_address(deployer: &str, tx_id: &str) -> String {
        let input = format!("{}:{}", deployer, tx_id);
        let hash = Sha256::digest(input.as_bytes());
        hex::encode(&hash[..20])
    }

    /// Returns a reference to a contract's info, or None if not deployed.
    pub fn get_contract(&self, address: &str) -> Option<&ContractInfo> {
        self.contracts.get(address)
    }

    /// Returns a mutable reference to a contract's info, or None if not deployed.
    pub fn get_contract_mut(&mut self, address: &str) -> Option<&mut ContractInfo> {
        self.contracts.get_mut(address)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credit_and_debit_round_trip() {
        let mut state = WorldState::new();
        state.credit("alice", 100);
        assert_eq!(state.get_balance("alice"), 100);

        state.debit("alice", 40).unwrap();
        assert_eq!(state.get_balance("alice"), 60);
    }

    #[test]
    fn debit_insufficient_balance() {
        let mut state = WorldState::new();
        state.credit("alice", 50);
        let result = state.debit("alice", 100);
        assert!(result.is_err());
        assert_eq!(state.get_balance("alice"), 50); // unchanged
    }

    #[test]
    fn debit_unknown_address_fails() {
        let mut state = WorldState::new();
        let result = state.debit("unknown", 1);
        assert!(result.is_err());
    }

    #[test]
    fn deploy_contract_creates_deterministic_address() {
        let mut state = WorldState::new();
        let addr1 = state.deploy_contract("deployer1", "tx1", "HALT".to_string());
        let addr2 = state.deploy_contract("deployer1", "tx1", "HALT".to_string());
        assert_eq!(addr1, addr2); // same inputs → same address

        let addr3 = state.deploy_contract("deployer1", "tx2", "HALT".to_string());
        assert_ne!(addr1, addr3); // different tx_id → different address
    }

    #[test]
    fn deploy_contract_initializes_storage_and_balance() {
        let mut state = WorldState::new();
        let addr = state.deploy_contract("deployer", "tx1", "PUSH 1\nHALT".to_string());

        let contract = state.get_contract(&addr).unwrap();
        assert_eq!(contract.code, "PUSH 1\nHALT");
        assert_eq!(contract.deployer, "deployer");
        assert!(contract.storage.is_empty());
        assert_eq!(state.get_balance(&addr), 0);
    }
}
