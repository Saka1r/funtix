pub mod outpoint;
pub mod transaction;
pub mod utxo;

pub use outpoint::OutPoint;
pub use transaction::{Transaction, TxInput, TxOutput};
pub use utxo::UtxoEntry;

pub const CHAIN_ID: u32 = 0x4655_4e54;
