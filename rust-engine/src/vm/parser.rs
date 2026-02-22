// vm/parser.rs — Parses human-readable assembly text into executable opcodes.
//
// Assembly format:
//   - One instruction per line
//   - Lines ending with ":" are labels (e.g., "loop:")
//   - Blank lines and lines starting with "#" are comments
//   - Instructions are case-insensitive
//   - PUSH takes an i64 literal: "PUSH 42"
//   - SLOAD/SSTORE take a storage key name: "SSTORE counter"
//   - JUMP/JUMPIF take a label name: "JUMP loop"
//
// Two-pass parsing:
//   Pass 1: Collect label → instruction index mappings
//   Pass 2: Parse opcodes, resolving label references to PC indices

use std::collections::HashMap;

use crate::vm::opcodes::Opcode;

/// Parses assembly source text into a list of executable opcodes.
///
/// Returns an error string if any line cannot be parsed, a referenced
/// label is not defined, or the program is empty.
pub fn parse_program(source: &str) -> Result<Vec<Opcode>, String> {
    let lines: Vec<&str> = source
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();

    if lines.is_empty() {
        return Err("Empty program".to_string());
    }

    // Pass 1: collect label positions (instruction index, not line index)
    let mut labels: HashMap<String, usize> = HashMap::new();
    let mut instruction_index = 0;
    for line in &lines {
        if line.ends_with(':') {
            let label = line.trim_end_matches(':').to_string();
            if labels.contains_key(&label) {
                return Err(format!("Duplicate label: '{}'", label));
            }
            labels.insert(label, instruction_index);
        } else {
            instruction_index += 1;
        }
    }

    // Pass 2: parse each non-label line into an opcode
    let mut program: Vec<Opcode> = Vec::new();
    for line in &lines {
        if line.ends_with(':') {
            continue; // Skip label definitions
        }

        let parts: Vec<&str> = line.splitn(2, ' ').collect();
        let mnemonic = parts[0].to_uppercase();
        let operand = parts.get(1).map(|s| s.trim());

        let opcode = match mnemonic.as_str() {
            "PUSH" => {
                let val_str = operand.ok_or("PUSH requires a value")?;
                let val: i64 = val_str
                    .parse()
                    .map_err(|e| format!("PUSH invalid value '{}': {}", val_str, e))?;
                Opcode::Push(val)
            }
            "ADD" => Opcode::Add,
            "SUB" => Opcode::Sub,
            "MUL" => Opcode::Mul,
            "DIV" => Opcode::Div,
            "EQ" => Opcode::Eq,
            "GT" => Opcode::Gt,
            "LT" => Opcode::Lt,
            "NOT" => Opcode::Not,
            "JUMP" => {
                let label = operand.ok_or("JUMP requires a label")?;
                let target = labels
                    .get(label)
                    .ok_or(format!("JUMP: undefined label '{}'", label))?;
                Opcode::Jump(*target)
            }
            "JUMPIF" => {
                let label = operand.ok_or("JUMPIF requires a label")?;
                let target = labels
                    .get(label)
                    .ok_or(format!("JUMPIF: undefined label '{}'", label))?;
                Opcode::JumpIf(*target)
            }
            "HALT" => Opcode::Halt,
            "SLOAD" => {
                let key = operand.ok_or("SLOAD requires a key")?.to_string();
                Opcode::SLoad(key)
            }
            "SSTORE" => {
                let key = operand.ok_or("SSTORE requires a key")?.to_string();
                Opcode::SStore(key)
            }
            "CALLER" => Opcode::Caller,
            "CALLVALUE" => Opcode::CallValue,
            "TRANSFER" => Opcode::Transfer,
            "BALANCE" => Opcode::Balance,
            "DUP" => Opcode::Dup,
            "POP" => Opcode::Pop,
            _ => return Err(format!("Unknown opcode: '{}'", mnemonic)),
        };

        program.push(opcode);
    }

    Ok(program)
}

/// Estimates the total gas cost of a program by summing all opcode costs.
///
/// This is a lower bound — actual execution may differ due to loops.
/// Useful for giving users a rough idea of gas needed.
pub fn estimate_gas(program: &[Opcode]) -> u64 {
    program.iter().map(|op| op.gas_cost()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_program() {
        let source = "PUSH 1\nPUSH 2\nADD\nHALT";
        let program = parse_program(source).unwrap();
        assert_eq!(program.len(), 4);
    }

    #[test]
    fn parse_with_comments_and_blank_lines() {
        let source = "# This is a comment\nPUSH 42\n\n# Another comment\nHALT";
        let program = parse_program(source).unwrap();
        assert_eq!(program.len(), 2);
    }

    #[test]
    fn parse_with_labels() {
        let source = "loop:\nPUSH 1\nJUMP loop";
        let program = parse_program(source).unwrap();
        assert_eq!(program.len(), 2);
        // JUMP should resolve to PC index 0
        match &program[1] {
            Opcode::Jump(target) => assert_eq!(*target, 0),
            _ => panic!("Expected Jump opcode"),
        }
    }

    #[test]
    fn parse_case_insensitive() {
        let source = "push 10\nadd\nhalt";
        let program = parse_program(source).unwrap();
        assert_eq!(program.len(), 3);
    }

    #[test]
    fn parse_sload_sstore() {
        let source = "SLOAD counter\nPUSH 1\nADD\nSSTORE counter\nHALT";
        let program = parse_program(source).unwrap();
        assert_eq!(program.len(), 5);
    }

    #[test]
    fn parse_invalid_opcode_errors() {
        let source = "FOOBAR";
        let result = parse_program(source);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Unknown opcode"));
    }

    #[test]
    fn parse_missing_label_errors() {
        let source = "JUMP nowhere";
        let result = parse_program(source);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("undefined label"));
    }

    #[test]
    fn parse_duplicate_label_errors() {
        let source = "loop:\nPUSH 1\nloop:\nHALT";
        let result = parse_program(source);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Duplicate label"));
    }

    #[test]
    fn parse_push_missing_value_errors() {
        let source = "PUSH";
        let result = parse_program(source);
        assert!(result.is_err());
    }

    #[test]
    fn parse_empty_program_errors() {
        let result = parse_program("");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Empty program"));
    }

    #[test]
    fn estimate_gas_simple_program() {
        let source = "PUSH 1\nPUSH 2\nADD\nHALT";
        let program = parse_program(source).unwrap();
        let gas = estimate_gas(&program);
        // PUSH(2) + PUSH(2) + ADD(3) + HALT(0) = 7
        assert_eq!(gas, 7);
    }
}
