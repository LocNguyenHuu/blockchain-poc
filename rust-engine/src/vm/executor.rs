// vm/executor.rs — Stack-based virtual machine execution engine.
//
// This is the core learning piece of the smart contract system. Each opcode
// manipulates a stack of i64 values, reads/writes contract storage, and costs
// gas. If gas runs out or an error occurs, all state changes are reverted
// (the original storage is preserved).
//
// Safety limits:
//   MAX_STACK_DEPTH = 256  — prevents stack overflow attacks
//   MAX_STEPS = 10,000     — prevents runaway loops even with high gas

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::vm::opcodes::Opcode;

/// Maximum stack depth to prevent stack overflow attacks.
const MAX_STACK_DEPTH: usize = 256;
/// Maximum number of instructions to execute (hard limit even if gas allows more).
const MAX_STEPS: u64 = 10_000;

/// The result of executing a contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    /// true if execution completed normally (HALT or end of program)
    pub success: bool,
    /// Total gas consumed during execution
    pub gas_used: u64,
    /// The stack state at the end of execution (top element is last)
    pub return_stack: Vec<i64>,
    /// Updated contract storage after execution (empty map if reverted)
    pub storage_updates: HashMap<String, i64>,
    /// Token transfers performed: Vec<(to_address, amount)>
    pub transfers: Vec<(String, i64)>,
    /// Error message if execution failed
    pub error: Option<String>,
    /// Log of executed opcodes for debugging
    pub trace: Vec<String>,
}

/// Context provided to the VM for each execution.
///
/// This tells the VM who is calling, how much was sent, and what
/// contract is being executed. All values are set by the block executor
/// before calling execute_contract.
pub struct ExecutionContext {
    /// The caller's public key (hex string)
    pub caller: String,
    /// Token amount sent with this transaction (in hundredths)
    pub call_value: i64,
    /// The contract's current token balance (in hundredths)
    pub contract_balance: i64,
    /// The contract's address (hex string)
    pub contract_address: String,
}

/// Executes a compiled program against contract storage with gas metering.
///
/// All state changes (storage writes, transfers) are applied to cloned copies.
/// If execution fails or runs out of gas, the returned result has empty
/// storage_updates and transfers — the caller should not apply them.
pub fn execute_contract(
    program: &[Opcode],
    storage: &HashMap<String, i64>,
    gas_limit: u64,
    ctx: &ExecutionContext,
) -> ExecutionResult {
    let mut stack: Vec<i64> = Vec::new();
    let mut gas_used: u64 = 0;
    let mut pc: usize = 0; // program counter
    let mut steps: u64 = 0;
    let mut trace: Vec<String> = Vec::new();

    // Work on cloned storage so we can revert on failure
    let mut local_storage = storage.clone();
    let mut transfers: Vec<(String, i64)> = Vec::new();
    let mut local_balance = ctx.contract_balance;

    // Compute a numeric hash of the caller address for stack use.
    // Uses the first 8 bytes of the address string as an i64.
    let caller_hash: i64 = {
        let bytes = ctx.caller.as_bytes();
        let mut hash: i64 = 0;
        for &b in bytes.iter().take(8) {
            hash = hash.wrapping_shl(8) | (b as i64);
        }
        hash
    };

    loop {
        // Reached end of program without HALT — treat as success
        if pc >= program.len() {
            break;
        }

        // Safety: prevent infinite loops regardless of gas
        steps += 1;
        if steps > MAX_STEPS {
            return error_result(
                "Execution exceeded maximum step limit",
                gas_used,
                stack,
                trace,
            );
        }

        let op = &program[pc];
        let cost = op.gas_cost();

        // Check gas before executing the opcode
        if gas_used + cost > gas_limit {
            return error_result(
                &format!(
                    "Out of gas at PC={} (used={}, limit={})",
                    pc, gas_used, gas_limit
                ),
                gas_used,
                stack,
                trace,
            );
        }
        gas_used += cost;

        trace.push(format!("PC={} {:?} gas={}", pc, op, gas_used));

        match op {
            // ── Arithmetic ──────────────────────────────────────────
            Opcode::Push(val) => {
                if stack.len() >= MAX_STACK_DEPTH {
                    return error_result("Stack overflow", gas_used, stack, trace);
                }
                stack.push(*val);
            }
            Opcode::Add => {
                let (a, b) = match pop_two(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                stack.push(a.wrapping_add(b));
            }
            Opcode::Sub => {
                let (a, b) = match pop_two(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                stack.push(a.wrapping_sub(b));
            }
            Opcode::Mul => {
                let (a, b) = match pop_two(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                stack.push(a.wrapping_mul(b));
            }
            Opcode::Div => {
                let (a, b) = match pop_two(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                if b == 0 {
                    return error_result("Division by zero", gas_used, stack, trace);
                }
                stack.push(a / b);
            }

            // ── Comparison ──────────────────────────────────────────
            Opcode::Eq => {
                let (a, b) = match pop_two(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                stack.push(if a == b { 1 } else { 0 });
            }
            Opcode::Gt => {
                let (a, b) = match pop_two(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                stack.push(if a > b { 1 } else { 0 });
            }
            Opcode::Lt => {
                let (a, b) = match pop_two(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                stack.push(if a < b { 1 } else { 0 });
            }
            Opcode::Not => {
                let a = match pop_one(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                stack.push(if a == 0 { 1 } else { 0 });
            }

            // ── Control flow ────────────────────────────────────────
            Opcode::Jump(target) => {
                pc = *target;
                continue; // Don't increment PC
            }
            Opcode::JumpIf(target) => {
                let cond = match pop_one(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                if cond != 0 {
                    pc = *target;
                    continue; // Don't increment PC
                }
            }
            Opcode::Halt => {
                break;
            }

            // ── State access ────────────────────────────────────────
            Opcode::SLoad(key) => {
                let val = *local_storage.get(key.as_str()).unwrap_or(&0);
                if stack.len() >= MAX_STACK_DEPTH {
                    return error_result("Stack overflow", gas_used, stack, trace);
                }
                stack.push(val);
            }
            Opcode::SStore(key) => {
                let val = match pop_one(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                local_storage.insert(key.clone(), val);
            }
            Opcode::Caller => {
                if stack.len() >= MAX_STACK_DEPTH {
                    return error_result("Stack overflow", gas_used, stack, trace);
                }
                stack.push(caller_hash);
            }
            Opcode::CallValue => {
                if stack.len() >= MAX_STACK_DEPTH {
                    return error_result("Stack overflow", gas_used, stack, trace);
                }
                stack.push(ctx.call_value);
            }

            // ── Token operations ────────────────────────────────────
            Opcode::Transfer => {
                let amount = match pop_one(&mut stack) {
                    Ok(v) => v,
                    Err(msg) => return error_result(&msg, gas_used, stack, trace),
                };
                if amount <= 0 {
                    return error_result(
                        "Transfer amount must be positive",
                        gas_used,
                        stack,
                        trace,
                    );
                }
                if local_balance < amount {
                    return error_result(
                        &format!(
                            "Contract balance insufficient: have {}, need {}",
                            local_balance, amount
                        ),
                        gas_used,
                        stack,
                        trace,
                    );
                }
                local_balance -= amount;
                transfers.push((ctx.caller.clone(), amount));
            }
            Opcode::Balance => {
                if stack.len() >= MAX_STACK_DEPTH {
                    return error_result("Stack overflow", gas_used, stack, trace);
                }
                stack.push(local_balance);
            }

            // ── Stack manipulation ──────────────────────────────────
            Opcode::Dup => {
                if stack.is_empty() {
                    return error_result("Stack underflow on DUP", gas_used, stack, trace);
                }
                let val = *stack.last().unwrap();
                if stack.len() >= MAX_STACK_DEPTH {
                    return error_result("Stack overflow", gas_used, stack, trace);
                }
                stack.push(val);
            }
            Opcode::Pop => {
                if stack.is_empty() {
                    return error_result("Stack underflow on POP", gas_used, stack, trace);
                }
                stack.pop();
            }
        }

        pc += 1;
    }

    // Successful execution — return the final state
    ExecutionResult {
        success: true,
        gas_used,
        return_stack: stack,
        storage_updates: local_storage,
        transfers,
        error: None,
        trace,
    }
}

/// Pops two values from the stack. Returns (first_pushed, second_pushed).
///
/// In a stack where you PUSH a then PUSH b, pop_two returns (a, b).
/// This means "a OP b" reads naturally: PUSH 10, PUSH 3, SUB → 10 - 3 = 7.
fn pop_two(stack: &mut Vec<i64>) -> Result<(i64, i64), String> {
    if stack.len() < 2 {
        return Err(format!(
            "Stack underflow: need 2 values, have {}",
            stack.len()
        ));
    }
    let b = stack.pop().unwrap();
    let a = stack.pop().unwrap();
    Ok((a, b))
}

/// Pops one value from the stack.
fn pop_one(stack: &mut Vec<i64>) -> Result<i64, String> {
    stack
        .pop()
        .ok_or_else(|| "Stack underflow: stack is empty".to_string())
}

/// Creates a failed ExecutionResult with empty state changes (reverted).
fn error_result(
    msg: &str,
    gas_used: u64,
    stack: Vec<i64>,
    trace: Vec<String>,
) -> ExecutionResult {
    ExecutionResult {
        success: false,
        gas_used,
        return_stack: stack,
        storage_updates: HashMap::new(),
        transfers: vec![],
        error: Some(msg.to_string()),
        trace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::parser::parse_program;

    /// Helper to create a minimal execution context.
    fn test_ctx() -> ExecutionContext {
        ExecutionContext {
            caller: "alice123".to_string(),
            call_value: 0,
            contract_balance: 0,
            contract_address: "contract1".to_string(),
        }
    }

    #[test]
    fn arithmetic_add() {
        let program = parse_program("PUSH 3\nPUSH 4\nADD\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![7]);
    }

    #[test]
    fn arithmetic_sub() {
        let program = parse_program("PUSH 10\nPUSH 3\nSUB\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![7]); // 10 - 3 = 7
    }

    #[test]
    fn arithmetic_mul_div() {
        let program = parse_program("PUSH 6\nPUSH 7\nMUL\nPUSH 2\nDIV\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![21]); // (6 * 7) / 2 = 21
    }

    #[test]
    fn division_by_zero() {
        let program = parse_program("PUSH 1\nPUSH 0\nDIV\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Division by zero"));
    }

    #[test]
    fn comparison_eq() {
        let program = parse_program("PUSH 5\nPUSH 5\nEQ\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![1]);
    }

    #[test]
    fn comparison_gt_lt() {
        let program = parse_program("PUSH 10\nPUSH 5\nGT\nPUSH 3\nPUSH 7\nLT\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![1, 1]); // 10 > 5 = true, 3 < 7 = true
    }

    #[test]
    fn logical_not() {
        let program = parse_program("PUSH 0\nNOT\nPUSH 42\nNOT\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![1, 0]); // NOT(0)=1, NOT(42)=0
    }

    #[test]
    fn sload_sstore() {
        let program =
            parse_program("PUSH 42\nSSTORE counter\nSLOAD counter\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![42]);
        assert_eq!(result.storage_updates.get("counter"), Some(&42));
    }

    #[test]
    fn sload_default_is_zero() {
        let program = parse_program("SLOAD missing_key\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![0]);
    }

    #[test]
    fn jump_unconditional() {
        // PUSH 1, JUMP skip, PUSH 999, skip: HALT
        let program = parse_program("PUSH 1\nJUMP skip\nPUSH 999\nskip:\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![1]); // 999 was skipped
    }

    #[test]
    fn jumpif_takes_branch() {
        let program = parse_program("PUSH 1\nJUMPIF end\nPUSH 999\nend:\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert!(result.return_stack.is_empty()); // 1 was consumed by JUMPIF, 999 skipped
    }

    #[test]
    fn jumpif_falls_through() {
        let program = parse_program("PUSH 0\nJUMPIF end\nPUSH 42\nend:\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![42]); // 0 = falsy, fell through to PUSH 42
    }

    #[test]
    fn gas_runs_out() {
        // Each PUSH costs 2 gas. 4 PUSHes = 8 gas. With limit 5, should fail.
        let program =
            parse_program("PUSH 1\nPUSH 2\nPUSH 3\nPUSH 4\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 5, &test_ctx());
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Out of gas"));
        // State should be reverted (empty storage)
        assert!(result.storage_updates.is_empty());
    }

    #[test]
    fn gas_is_tracked_correctly() {
        // PUSH(2) + PUSH(2) + ADD(3) + HALT(0) = 7
        let program = parse_program("PUSH 1\nPUSH 2\nADD\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.gas_used, 7);
    }

    #[test]
    fn stack_overflow() {
        // Push 257 values (MAX_STACK_DEPTH is 256)
        let mut source = String::new();
        for i in 0..257 {
            source.push_str(&format!("PUSH {}\n", i));
        }
        source.push_str("HALT");
        let program = parse_program(&source).unwrap();
        let result = execute_contract(&program, &HashMap::new(), 10000, &test_ctx());
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Stack overflow"));
    }

    #[test]
    fn stack_underflow() {
        let program = parse_program("ADD\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Stack underflow"));
    }

    #[test]
    fn dup_and_pop() {
        let program = parse_program("PUSH 42\nDUP\nPOP\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack, vec![42]); // DUP made 2, POP removed 1
    }

    #[test]
    fn caller_opcode() {
        let program = parse_program("CALLER\nHALT").unwrap();
        let result = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.return_stack.len(), 1);
        assert_ne!(result.return_stack[0], 0); // Should be some hash of "alice123"
    }

    #[test]
    fn callvalue_opcode() {
        let program = parse_program("CALLVALUE\nHALT").unwrap();
        let mut ctx = test_ctx();
        ctx.call_value = 500;
        let result = execute_contract(&program, &HashMap::new(), 100, &ctx);
        assert!(result.success);
        assert_eq!(result.return_stack, vec![500]);
    }

    #[test]
    fn transfer_from_contract() {
        let program = parse_program("PUSH 100\nTRANSFER\nHALT").unwrap();
        let mut ctx = test_ctx();
        ctx.contract_balance = 200;
        let result = execute_contract(&program, &HashMap::new(), 100, &ctx);
        assert!(result.success);
        assert_eq!(result.transfers, vec![("alice123".to_string(), 100)]);
    }

    #[test]
    fn transfer_insufficient_balance() {
        let program = parse_program("PUSH 100\nTRANSFER\nHALT").unwrap();
        let mut ctx = test_ctx();
        ctx.contract_balance = 50; // Not enough
        let result = execute_contract(&program, &HashMap::new(), 100, &ctx);
        assert!(!result.success);
        assert!(result.error.unwrap().contains("insufficient"));
    }

    #[test]
    fn balance_opcode() {
        let program = parse_program("BALANCE\nHALT").unwrap();
        let mut ctx = test_ctx();
        ctx.contract_balance = 1500;
        let result = execute_contract(&program, &HashMap::new(), 100, &ctx);
        assert!(result.success);
        assert_eq!(result.return_stack, vec![1500]);
    }

    #[test]
    fn counter_contract() {
        // The canonical example contract: increment a counter
        let source = "SLOAD counter\nPUSH 1\nADD\nSSTORE counter\nHALT";
        let program = parse_program(source).unwrap();

        // First execution: counter goes from 0 to 1
        let result1 = execute_contract(&program, &HashMap::new(), 100, &test_ctx());
        assert!(result1.success);
        assert_eq!(result1.storage_updates.get("counter"), Some(&1));

        // Second execution: pass previous storage, counter goes from 1 to 2
        let result2 = execute_contract(&program, &result1.storage_updates, 100, &test_ctx());
        assert!(result2.success);
        assert_eq!(result2.storage_updates.get("counter"), Some(&2));
    }

    #[test]
    fn max_steps_exceeded() {
        // Infinite loop: PUSH 1, JUMP to start
        let program = parse_program("start:\nPUSH 1\nPOP\nJUMP start").unwrap();
        let result = execute_contract(&program, &HashMap::new(), u64::MAX, &test_ctx());
        assert!(!result.success);
        assert!(result.error.unwrap().contains("maximum step limit"));
    }

    #[test]
    fn existing_storage_is_preserved() {
        // Load and store a different key; original key should still exist
        let mut initial = HashMap::new();
        initial.insert("existing".to_string(), 99);

        let program = parse_program("PUSH 42\nSSTORE new_key\nHALT").unwrap();
        let result = execute_contract(&program, &initial, 100, &test_ctx());
        assert!(result.success);
        assert_eq!(result.storage_updates.get("existing"), Some(&99));
        assert_eq!(result.storage_updates.get("new_key"), Some(&42));
    }
}
