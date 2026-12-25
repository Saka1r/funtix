pub mod error;
pub mod set;

pub use error::CheckError;
pub use set::UtxoSet;

use crate::primitives::{OutPoint, UtxoEntry};

pub const COINBASE_MATURITY: u32 = 100;
pub const MAX_INPUTS: usize = 100;
pub const MAX_OUTPUTS: usize = 100;

/// Транзакция, прошедшая ВСЕ проверки, включая подписи.
/// Поля приватные: снаружи подделать "проверенность" нельзя.
/// Clone НЕ выводим — чтобы нельзя было применить дважды.
pub struct CheckedTx {
    txid: [u8; 32],
    spent: Vec<(OutPoint, UtxoEntry)>,
    created: Vec<(OutPoint, UtxoEntry)>,
    fee: u64,
}

impl CheckedTx {
    pub fn txid(&self) -> [u8; 32] {
        self.txid
    }

    pub fn fee(&self) -> u64 {
        self.fee
    }
}

/// Данные для точного отката.
pub struct UndoTx {
    txid: [u8; 32],
    spent: Vec<(OutPoint, UtxoEntry)>,
    created: Vec<OutPoint>,
    fee: u64,
}

impl UndoTx {
    pub fn txid(&self) -> [u8; 32] {
        self.txid
    }

    pub fn fee(&self) -> u64 {
        self.fee
    }
}
