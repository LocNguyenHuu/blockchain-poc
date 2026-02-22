// vm/opcodes.rs — Defines all opcodes the VM can execute.
//
// Each opcode is a single instruction with a fixed gas cost. The enum
// carries any immediate operands (e.g., PUSH carries a value, JUMP
// carries a resolved program counter index).
//
// 20 opcodes in 6 categories:
//   Arithmetic   — PUSH, ADD, SUB, MUL, DIV
//   Comparison   — EQ, GT, LT, NOT
//   Control flow — JUMP, JUMPIF, HALT
//   State access — SLOAD, SSTORE, CALLER, CALLVALUE
//   Tokens       — TRANSFER, BALANCE
//   Stack        — DUP, POP

/// A single instruction the VM can execute.
#[derive(Debug, Clone)]
pub enum Opcode {
    // ── Arithmetic ──────────────────────────────────────────────────
    /// Push a literal i64 value onto the stack
    Push(i64),
    /// Pop two values, push their sum
    Add,
    /// Pop two values (a then b), push a - b
    Sub,
    /// Pop two values, push their product
    Mul,
    /// Pop two values (a then b), push a / b (integer division, error if b=0)
    Div,

    // ── Comparison ──────────────────────────────────────────────────
    /// Pop two values, push 1 if equal, 0 otherwise
    Eq,
    /// Pop two values (a then b), push 1 if a > b, 0 otherwise
    Gt,
    /// Pop two values (a then b), push 1 if a < b, 0 otherwise
    Lt,
    /// Pop one value, push 1 if zero, 0 otherwise (logical NOT)
    Not,

    // ── Control flow ────────────────────────────────────────────────
    /// Unconditional jump to program counter index (resolved from label)
    Jump(usize),
    /// Pop top of stack; jump to index if nonzero
    JumpIf(usize),
    /// Stop execution successfully
    Halt,

    // ── State access ────────────────────────────────────────────────
    /// Load value from contract storage by key (default 0 if absent)
    SLoad(String),
    /// Pop top of stack and store into contract storage at key
    SStore(String),
    /// Push a numeric hash of the caller's address onto the stack
    Caller,
    /// Push the token amount sent with this transaction
    CallValue,

    // ── Token operations ────────────────────────────────────────────
    /// Pop amount from stack, transfer from contract to the caller
    Transfer,
    /// Push the contract's own token balance
    Balance,

    // ── Stack manipulation ──────────────────────────────────────────
    /// Duplicate the top of the stack
    Dup,
    /// Discard the top of the stack
    Pop,
}

impl Opcode {
    /// Returns the gas cost for executing this opcode.
    ///
    /// Costs are chosen to roughly reflect computational expense:
    /// storage operations are most expensive (10 for write, 5 for read),
    /// transfers are expensive (15), arithmetic is cheap (3), and
    /// stack/push operations are cheapest (2).
    pub fn gas_cost(&self) -> u64 {
        match self {
            Opcode::Push(_) => 2,
            Opcode::Add | Opcode::Sub | Opcode::Mul | Opcode::Div => 3,
            Opcode::Eq | Opcode::Gt | Opcode::Lt | Opcode::Not => 3,
            Opcode::Jump(_) | Opcode::JumpIf(_) => 5,
            Opcode::Halt => 0,
            Opcode::SLoad(_) => 5,
            Opcode::SStore(_) => 10,
            Opcode::Caller | Opcode::CallValue => 2,
            Opcode::Transfer => 15,
            Opcode::Balance => 5,
            Opcode::Dup | Opcode::Pop => 2,
        }
    }
}
