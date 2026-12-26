use sha2::{Digest, Sha256};

use crate::primitives::{Block, BlockHeader, CoinbaseTx, Transaction};

use super::codec::{write_bytes, write_u32, write_u64};
use super::txid::txid;

pub const DOMAIN_BLOCK: &[u8] = b"Funtix/block/v1";
pub const DOMAIN_COINBASE: &[u8] = b"Funtix/coinbase/v1";
pub const DOMAIN_WITNESS: &[u8] = b"Funtix/witness/v1";

const DOMAIN_MERKLE_LEAF: &[u8] = b"Funtix/merkle/leaf/v1";
const DOMAIN_MERKLE_NODE: &[u8] = b"Funtix/merkle/node/v1";
const DOMAIN_MERKLE_ROOT: &[u8] = b"Funtix/merkle/root/v1";
const DOMAIN_MERKLE_EMPTY: &[u8] = b"Funtix/merkle/empty/v1";

fn sha256(data: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(data);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn sha256d(data: &[u8]) -> [u8; 32] {
    sha256(&sha256(data))
}

/// Каноническая сериализация заголовка.
/// Порядок полей фиксирован навсегда.
pub fn serialize_header(buf: &mut Vec<u8>, header: &BlockHeader) {
    write_u32(buf, header.version);
    write_u32(buf, header.height);
    write_bytes(buf, &header.prev_hash);
    write_u64(buf, header.timestamp);
    write_bytes(buf, &header.merkle_root);
    write_bytes(buf, &header.witness_root);
    write_bytes(buf, &header.target);
    write_u64(buf, header.nonce);
}

/// Идентификатор блока = double-SHA256 от канонического заголовка.
pub fn block_hash(header: &BlockHeader) -> [u8; 32] {
    let mut buf = Vec::new();
    buf.extend_from_slice(DOMAIN_BLOCK);
    serialize_header(&mut buf, header);
    sha256d(&buf)
}

/// txid coinbase.
/// Height обязателен: иначе coinbase разных блоков может совпасть.
pub fn coinbase_txid(coinbase: &CoinbaseTx) -> [u8; 32] {
    let mut buf = Vec::new();

    buf.extend_from_slice(DOMAIN_COINBASE);
    write_u32(&mut buf, coinbase.version);
    write_u32(&mut buf, coinbase.chain_id);
    write_u32(&mut buf, coinbase.height);
    write_u64(&mut buf, coinbase.extra_nonce);

    write_u32(&mut buf, coinbase.outputs.len() as u32);
    for output in &coinbase.outputs {
        write_u64(&mut buf, output.value);
        write_bytes(&mut buf, &output.pubkey);
    }

    sha256(&buf)
}

/// Коммитмент к подписям обычной транзакции.
/// txid уже коммитит содержание, но не подписи.
pub fn witness_hash(tx: &Transaction) -> [u8; 32] {
    let mut buf = Vec::new();

    buf.extend_from_slice(DOMAIN_WITNESS);
    buf.extend_from_slice(&txid(tx));

    for input in &tx.inputs {
        buf.extend_from_slice(&input.pubkey);
        buf.extend_from_slice(&input.signature);
    }

    sha256(&buf)
}

fn merkle_root(leaves: &[[u8; 32]]) -> [u8; 32] {
    let count = leaves.len() as u64;

    if leaves.is_empty() {
        let mut buf = Vec::new();
        buf.extend_from_slice(DOMAIN_MERKLE_EMPTY);
        write_u64(&mut buf, count);
        return sha256(&buf);
    }

    let mut level: Vec<[u8; 32]> = leaves
        .iter()
        .map(|leaf| {
            let mut buf = Vec::new();
            buf.extend_from_slice(DOMAIN_MERKLE_LEAF);
            buf.extend_from_slice(leaf);
            sha256(&buf)
        })
        .collect();

    while level.len() > 1 {
        if level.len() % 2 == 1 {
            if let Some(last) = level.last().copied() {
                level.push(last);
            }
        }

        let mut next = Vec::with_capacity(level.len() / 2);

        for pair in level.chunks(2) {
            if let [left, right] = pair {
                let mut buf = Vec::new();
                buf.extend_from_slice(DOMAIN_MERKLE_NODE);
                buf.extend_from_slice(left);
                buf.extend_from_slice(right);
                next.push(sha256(&buf));
            }
        }

        level = next;
    }

    let root = level.into_iter().next().unwrap_or([0u8; 32]);

    let mut buf = Vec::new();
    buf.extend_from_slice(DOMAIN_MERKLE_ROOT);
    write_u64(&mut buf, count);
    buf.extend_from_slice(&root);
    sha256(&buf)
}

/// Считает оба корня для блока.
/// Coinbase считается первой транзакцией.
pub fn block_roots(block: &Block) -> ([u8; 32], [u8; 32]) {
    let cb_id = coinbase_txid(&block.coinbase);

    let mut txids = vec![cb_id];
    let mut witnesses = vec![cb_id];

    for tx in &block.transactions {
        txids.push(txid(tx));
        witnesses.push(witness_hash(tx));
    }

    (merkle_root(&txids), merkle_root(&witnesses))
}
