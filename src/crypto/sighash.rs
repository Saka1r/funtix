use sha2::{Digest, Sha256};

use crate::primitives::{Transaction, UtxoEntry};
use crate::serialize::codec::{write_bytes, write_u32, write_u64};
use crate::serialize::txid::txid;

pub const DOMAIN_SIGHASH: &[u8] = b"Funtix/sighash/v1";

/// То, что подписывает кошелёк для конкретного входа.
pub fn sighash(tx: &Transaction, input_index: usize, utxo: &UtxoEntry) -> [u8; 32] {
    let id = txid(tx);

    let mut buf = Vec::new();

    buf.extend_from_slice(DOMAIN_SIGHASH);
    write_u32(&mut buf, tx.chain_id);
    write_bytes(&mut buf, &id);
    write_u32(&mut buf, input_index as u32);
    write_u64(&mut buf, utxo.value);
    write_bytes(&mut buf, &utxo.pubkey);

    let digest = Sha256::digest(&buf);
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&digest);
    hash
}
