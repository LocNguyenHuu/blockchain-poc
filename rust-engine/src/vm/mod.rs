// vm/mod.rs — Stack-based virtual machine for smart contract execution.
//
// Inspired by Ethereum's EVM but about 10x simpler. The VM executes
// human-readable assembly instructions with gas metering to prevent
// infinite loops. Each contract gets its own key-value storage.
//
// Module structure:
//   opcodes.rs  — Opcode enum and gas costs
//   parser.rs   — Text assembly → Vec<Opcode>
//   executor.rs — Stack VM execution loop

pub mod executor;
pub mod opcodes;
pub mod parser;

pub use executor::{execute_contract, ExecutionContext, ExecutionResult};
pub use parser::parse_program;
