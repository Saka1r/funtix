#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UtxoEntry {
    pub value: u64,
    pub pubkey: [u8; 32],
    pub height: u32,
    pub is_coinbase: bool,
}
