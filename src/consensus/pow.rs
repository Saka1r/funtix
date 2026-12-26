use crate::primitives::BlockHeader;
use crate::serialize::block::block_hash;

/// Проверка Proof of Work.
/// Hash заголовка должен быть <= target.
pub fn check_pow(header: &BlockHeader) -> bool {
    block_hash(header) <= header.target
}

/// Простой майнер для локального тестнета.
/// Перебирает nonce.
pub fn mine(header: &mut BlockHeader, max_tries: u64) -> bool {
    for _ in 0..max_tries {
        if check_pow(header) {
            return true;
        }

        header.nonce = header.nonce.wrapping_add(1);
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header_with_target(target: [u8; 32]) -> BlockHeader {
        BlockHeader {
            version: 1,
            height: 0,
            prev_hash: [0u8; 32],
            timestamp: 0,
            merkle_root: [0u8; 32],
            witness_root: [0u8; 32],
            target,
            nonce: 0,
        }
    }

    #[test]
    fn easy_target_mines() {
        let mut header = header_with_target([0xFFu8; 32]);
        assert!(mine(&mut header, 10));
        assert!(check_pow(&header));
    }

    #[test]
    fn impossible_target_fails() {
        let mut header = header_with_target([0u8; 32]);
        assert!(!mine(&mut header, 100));
    }

    #[test]
    fn nonce_changes_hash() {
        let mut a = header_with_target([0xFFu8; 32]);
        let mut b = a.clone();

        b.nonce = 1;

        assert_ne!(block_hash(&a), block_hash(&b));
    }
}
