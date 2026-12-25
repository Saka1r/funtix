use crate::primitives::{TxInput, TxOutput};

use super::codec::{write_bytes, write_u32, write_u64};

// Формат: [ value: u64 LE ][ pubkey: 32 байта ]
pub fn serialize_tx_output(buf: &mut Vec<u8>, output: &TxOutput) {
    write_u64(buf, output.value);
    write_bytes(buf, &output.pubkey);
}
// [ prevout.txid: 32 байта ][ prevout.index: u32 LE ]
pub fn serialize_tx_input(buf: &mut Vec<u8>, input: &TxInput) {
    write_bytes(buf, &input.prevout.txid);
    write_u32(buf, input.prevout.index);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::{OutPoint, TxInput, TxOutput};

    #[test]
    fn serialize_tx_output_is_40_bytes() {
        let output = TxOutput {
            value: 1,
            pubkey: [0xAB; 32],
        };

        let mut buf = Vec::new();
        serialize_tx_output(&mut buf, &output);

        let mut expected = vec![0u8; 8];
        expected[0] = 1; // value = 1 в little-endian
        expected.extend_from_slice(&[0xAB; 32]);

        assert_eq!(buf, expected);
    }

    #[test]
    fn serialize_tx_input_is_36_bytes() {
        let input = TxInput {
            prevout: OutPoint {
                txid: [0xAB; 32],
                index: 1,
            },
            pubkey: [0; 32],
            signature: [0; 64],
        };

        let mut buf = Vec::new();
        serialize_tx_input(&mut buf, &input);

        // 32 байта txid + 4 байта index = 36
        assert_eq!(buf.len(), 36);

        let mut expected = vec![0xAB; 32];
        expected.extend_from_slice(&1u32.to_le_bytes());

        assert_eq!(buf, expected);
    }
}
