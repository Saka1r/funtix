use crate::primitives::{Transaction, TxOutput};

/// Специальная транзакция награды майнера.
/// Не имеет входов и подписей.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoinbaseTx {
    pub version: u32,
    pub chain_id: u32,
    pub height: u32,
    pub extra_nonce: u64,
    pub outputs: Vec<TxOutput>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockHeader {
    pub version: u32,
    pub height: u32,
    pub prev_hash: [u8; 32],
    pub timestamp: u64,

    /// Коммитит txid транзакций.
    pub merkle_root: [u8; 32],

    /// Коммитит подписи / witness-данные.
    pub witness_root: [u8; 32],

    /// PoW target. Hash заголовка должен быть <= target.
    pub target: [u8; 32],

    pub nonce: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub header: BlockHeader,
    pub coinbase: CoinbaseTx,
    pub transactions: Vec<Transaction>,
}
