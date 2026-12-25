use sha2::{Digest, Sha256};

use crate::primitives::Transaction;

use super::codec::{write_bytes, write_u32, write_u64};

pub const DOMAIN_TXID: &[u8] = b"Funtix/txid/v1";

/// Идентификатор транзакции.
/// Подписи и pubkey входов НЕ входят — защита от malleability.
pub fn txid(tx: &Transaction) -> [u8; 32] {
    let mut buf = Vec::new();

    buf.extend_from_slice(DOMAIN_TXID);
    write_u32(&mut buf, tx.version);
    write_u32(&mut buf, tx.chain_id);

    write_u32(&mut buf, tx.inputs.len() as u32);
    for input in &tx.inputs {
        write_bytes(&mut buf, &input.prevout.txid);
        write_u32(&mut buf, input.prevout.index);
    }

    write_u32(&mut buf, tx.outputs.len() as u32);
    for output in &tx.outputs {
        write_u64(&mut buf, output.value);
        write_bytes(&mut buf, &output.pubkey);
    }

    let digest = Sha256::digest(&buf);
    let mut id = [0u8; 32];
    id.copy_from_slice(&digest);
    id
}
