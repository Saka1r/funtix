pub mod error;
pub mod set;

pub use error::CheckError;
pub use set::UtxoSet;

use crate::primitives::{OutPoint, UtxoEntry};

pub const COINBASE_MATURITY: u32 = 100;
pub const MAX_INPUTS: usize = 100;
pub const MAX_OUTPUTS: usize = 100;
pub const MAX_BLOCK_TXS: usize = 1000;

pub struct CheckedTx {
    pub(super) txid: [u8; 32],
    pub(super) spent: Vec<(OutPoint, UtxoEntry)>,
    pub(super) created: Vec<(OutPoint, UtxoEntry)>,
    pub(super) fee: u64,
}

impl CheckedTx {
    pub fn txid(&self) -> [u8; 32] {
        self.txid
    }
    pub fn fee(&self) -> u64 {
        self.fee
    }
}

pub struct UndoTx {
    pub(super) txid: [u8; 32],
    pub(super) spent: Vec<(OutPoint, UtxoEntry)>,
    pub(super) created: Vec<OutPoint>,
    pub(super) fee: u64,
}

impl UndoTx {
    pub fn txid(&self) -> [u8; 32] {
        self.txid
    }
    pub fn fee(&self) -> u64 {
        self.fee
    }
}

pub struct CheckedBlock {
    pub(super) hash: [u8; 32],
    pub(super) height: u32,
    pub(super) coinbase_outputs: Vec<(OutPoint, UtxoEntry)>,
    pub(super) txs: Vec<CheckedTx>,
}

impl CheckedBlock {
    pub fn hash(&self) -> [u8; 32] {
        self.hash
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn tx_count(&self) -> usize {
        self.txs.len()
    }
}

pub struct UndoBlock {
    pub(super) hash: [u8; 32],
    pub(super) height: u32,
    pub(super) coinbase_outpoints: Vec<OutPoint>,
    pub(super) tx_undos: Vec<UndoTx>,
}

impl UndoBlock {
    pub fn hash(&self) -> [u8; 32] {
        self.hash
    }
    pub fn height(&self) -> u32 {
        self.height
    }
}
