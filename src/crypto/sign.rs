use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

use crate::primitives::{Transaction, UtxoEntry};

use super::sighash::sighash;

#[derive(Debug)]
pub enum SignError {
    MissingUtxo,
    WrongOwner,
    BadPublicKey,
    BadSignature,
}

/// Проверка, что байты — валидная точка Ed25519.
pub fn is_valid_pubkey(bytes: &[u8; 32]) -> bool {
    VerifyingKey::from_bytes(bytes).is_ok()
}

/// Подписывает один вход. Кошелёк вызывает это для каждого своего входа.
pub fn sign_input(
    tx: &mut Transaction,
    input_index: usize,
    utxo: &UtxoEntry,
    key: &SigningKey,
) -> Result<(), SignError> {
    let pubkey = key.verifying_key().to_bytes();

    if pubkey != utxo.pubkey {
        return Err(SignError::WrongOwner);
    }

    let message = sighash(tx, input_index, utxo);
    let signature = key.sign(&message);

    tx.inputs[input_index].pubkey = pubkey;
    tx.inputs[input_index].signature = signature.to_bytes();

    Ok(())
}

/// Проверяет подпись одного входа. Вызывается узлом в check().
pub fn verify_input(
    tx: &Transaction,
    input_index: usize,
    utxo: &UtxoEntry,
) -> Result<(), SignError> {
    let input = &tx.inputs[input_index];

    if input.pubkey != utxo.pubkey {
        return Err(SignError::WrongOwner);
    }

    let verifying_key =
        VerifyingKey::from_bytes(&input.pubkey).map_err(|_| SignError::BadPublicKey)?;

    let signature = Signature::from_bytes(&input.signature);
    let message = sighash(tx, input_index, utxo);

    verifying_key
        .verify_strict(&message, &signature)
        .map_err(|_| SignError::BadSignature)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::keys::generate_keypair;
    use crate::primitives::{CHAIN_ID, OutPoint, TxInput, TxOutput};

    fn setup() -> (Transaction, UtxoEntry, SigningKey) {
        let alice = generate_keypair();
        let bob = generate_keypair();

        let utxo = UtxoEntry {
            value: 100,
            pubkey: alice.verifying_key().to_bytes(),
            height: 0,
            is_coinbase: false,
        };

        let tx = Transaction {
            version: 1,
            chain_id: CHAIN_ID,
            inputs: vec![TxInput {
                prevout: OutPoint {
                    txid: [1u8; 32],
                    index: 0,
                },
                pubkey: [0u8; 32],
                signature: [0u8; 64],
            }],
            outputs: vec![
                TxOutput {
                    value: 70,
                    pubkey: bob.verifying_key().to_bytes(),
                },
                TxOutput {
                    value: 29,
                    pubkey: alice.verifying_key().to_bytes(),
                },
            ],
        };

        (tx, utxo, alice)
    }

    #[test]
    fn sign_then_verify() {
        let (mut tx, utxo, alice) = setup();
        sign_input(&mut tx, 0, &utxo, &alice).unwrap();
        assert!(verify_input(&tx, 0, &utxo).is_ok());
    }

    #[test]
    fn tampered_signature_rejected() {
        let (mut tx, utxo, alice) = setup();
        sign_input(&mut tx, 0, &utxo, &alice).unwrap();
        tx.inputs[0].signature[0] ^= 1;
        assert!(verify_input(&tx, 0, &utxo).is_err());
    }

    #[test]
    fn tampered_amount_rejected() {
        let (mut tx, utxo, alice) = setup();
        sign_input(&mut tx, 0, &utxo, &alice).unwrap();
        tx.outputs[0].value = 99; // атакующий меняет получателя суммы
        assert!(verify_input(&tx, 0, &utxo).is_err());
    }

    #[test]
    fn wrong_owner_rejected() {
        let (mut tx, utxo, _) = setup();
        let mallory = generate_keypair();
        assert!(sign_input(&mut tx, 0, &utxo, &mallory).is_err());
    }
}
