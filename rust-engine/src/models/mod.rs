// models/mod.rs — Re-exports the Block and Transaction types used throughout the engine.
// Both types are serializable to JSON and must match the Go node's struct definitions exactly.

pub mod block;
pub mod transaction;

pub use block::Block;
pub use transaction::Transaction;
