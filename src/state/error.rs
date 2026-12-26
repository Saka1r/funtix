use thiserror::Error;

use crate::primitives::OutPoint;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CheckError {
    // ---------- общие: и для tx, и для блока ----------
    #[error("unsupported version")]
    UnsupportedVersion,

    #[error("wrong chain id")]
    WrongChain,

    #[error("arithmetic overflow")]
    Overflow,

    #[error("zero-value output")]
    ZeroOutput,

    #[error("invalid output pubkey")]
    BadOutputPubkey,

    #[error("output already exists {0:?}")]
    OutputAlreadyExists(OutPoint),

    // ---------- транзакции ----------
    #[error("no inputs")]
    EmptyInputs,

    #[error("no outputs")]
    EmptyOutputs,

    #[error("too many inputs")]
    TooManyInputs,

    #[error("too many outputs")]
    TooManyOutputs,

    #[error("duplicate input {0:?}")]
    DuplicateInput(OutPoint),

    #[error("missing utxo {0:?}")]
    MissingUtxo(OutPoint),

    #[error("wrong owner")]
    WrongOwner,

    #[error("bad signature")]
    BadSignature,

    #[error("immature coinbase {outpoint:?} created at {created_at}, spend height {spend_height}")]
    ImmatureCoinbase {
        outpoint: OutPoint,
        created_at: u32,
        spend_height: u32,
    },

    #[error("outputs {outputs} exceed inputs {inputs}")]
    InsufficientFunds { inputs: u64, outputs: u64 },

    // ---------- блок ----------
    #[error("proof of work does not meet target")]
    BadPow,

    #[error("prev_hash does not match parent block hash")]
    BadPrevHash,

    #[error("bad height: expected {expected}, got {got}")]
    BadHeight { expected: u32, got: u32 },

    #[error("merkle_root does not match block body")]
    BadMerkleRoot,

    #[error("witness_root does not match block signatures")]
    BadWitnessRoot,

    #[error("too many transactions in block")]
    TooManyTransactions,

    #[error("coinbase has no outputs")]
    EmptyCoinbase,

    #[error("coinbase height {coinbase} != block height {block}")]
    BadCoinbaseHeight { block: u32, coinbase: u32 },

    #[error("coinbase claims {claimed}, allowed {allowed}")]
    CoinbaseTooLarge { claimed: u64, allowed: u64 },
}
