use thiserror::Error;

use crate::primitives::OutPoint;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CheckError {
    #[error("unsupported version")]
    UnsupportedVersion,

    #[error("wrong chain id")]
    WrongChain,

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

    #[error("immature coinbase {outpoint:?} at height {spend_height}")]
    ImmatureCoinbase {
        outpoint: OutPoint,
        created_at: u32,
        spend_height: u32,
    },

    #[error("arithmetic overflow")]
    Overflow,

    #[error("outputs {outputs} exceed inputs {inputs}")]
    InsufficientFunds { inputs: u64, outputs: u64 },

    #[error("zero-value output")]
    ZeroOutput,

    #[error("invalid output pubkey")]
    BadOutputPubkey,

    #[error("output already exists {0:?}")]
    OutputAlreadyExists(OutPoint),
}
