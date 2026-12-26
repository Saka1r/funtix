use std::collections::{BTreeMap, BTreeSet};

use crate::crypto::sign::{SignError, is_valid_pubkey, verify_input};
use crate::primitives::{BlockHeader, CHAIN_ID, CoinbaseTx, OutPoint, Transaction, UtxoEntry};
use crate::serialize::txid::txid;

use super::{COINBASE_MATURITY, CheckError, CheckedTx, MAX_INPUTS, MAX_OUTPUTS, UndoTx};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct UtxoSet {
    entries: BTreeMap<OutPoint, UtxoEntry>,
}

pub struct Block {
    pub header: BlockHeader,
    pub transaction: Vec<Transaction>,
    pub coinbase: CoinbaseTx,
}

pub struct CheckedBlock(Block);

impl CheckedBlock {
    pub fn validate(block: Block) -> Result<Self, ValidationError>{
        //проверки
        Ok(CheckedBlock(block))
    }
}

pub struct UndoBlock{
    
}

impl UtxoSet {
    pub fn from_genesis(outputs: Vec<(OutPoint, UtxoEntry)>) -> Result<Self, CheckError> {
        let mut entries = BTreeMap::new();

        for (outpoint, entry) in outputs {
            if entries.contains_key(&outpoint) {
                return Err(CheckError::OutputAlreadyExists(outpoint));
            }
            entries.insert(outpoint, entry);
        }

        Ok(Self { entries })
    }

    pub fn get(&self, outpoint: &OutPoint) -> Option<&UtxoEntry> {
        self.entries.get(outpoint)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn total_value(&self) -> u128 {
        self.entries.values().map(|entry| entry.value as u128).sum()
    }
    /// Все проверки. Состояние НЕ меняется (&self).
    pub fn check(&self, tx: &Transaction, spend_height: u32) -> Result<CheckedTx, CheckError> {
        // --- структура и лимиты: ДО вычисления txid ---
        if tx.version != 1 {
            return Err(CheckError::UnsupportedVersion);
        }
        if tx.chain_id != CHAIN_ID {
            return Err(CheckError::WrongChain);
        }
        if tx.inputs.is_empty() {
            return Err(CheckError::EmptyInputs);
        }
        if tx.outputs.is_empty() {
            return Err(CheckError::EmptyOutputs);
        }
        if tx.inputs.len() > MAX_INPUTS {
            return Err(CheckError::TooManyInputs);
        }
        if tx.outputs.len() > MAX_OUTPUTS {
            return Err(CheckError::TooManyOutputs);
        }

        let id = txid(tx);

        // --- входы ---
        let mut seen = BTreeSet::new();
        let mut spent = Vec::with_capacity(tx.inputs.len());
        let mut sum_inputs: u64 = 0;

        for (index, input) in tx.inputs.iter().enumerate() {
            let outpoint = input.prevout;

            if !seen.insert(outpoint) {
                return Err(CheckError::DuplicateInput(outpoint));
            }

            let entry = self
                .entries
                .get(&outpoint)
                .ok_or(CheckError::MissingUtxo(outpoint))?;

            if entry.is_coinbase {
                let mature_at = entry
                    .height
                    .checked_add(COINBASE_MATURITY)
                    .ok_or(CheckError::Overflow)?;

                if spend_height < mature_at {
                    return Err(CheckError::ImmatureCoinbase {
                        outpoint,
                        created_at: entry.height,
                        spend_height,
                    });
                }
            }

            // Владелец + подпись.
            verify_input(tx, index, entry).map_err(|e| match e {
                SignError::WrongOwner => CheckError::WrongOwner,
                _ => CheckError::BadSignature,
            })?;

            sum_inputs = sum_inputs
                .checked_add(entry.value)
                .ok_or(CheckError::Overflow)?;

            spent.push((outpoint, entry.clone()));
        }

        // --- выходы ---
        let mut sum_outputs: u64 = 0;

        for output in &tx.outputs {
            if output.value == 0 {
                return Err(CheckError::ZeroOutput);
            }
            if !is_valid_pubkey(&output.pubkey) {
                return Err(CheckError::BadOutputPubkey);
            }

            sum_outputs = sum_outputs
                .checked_add(output.value)
                .ok_or(CheckError::Overflow)?;
        }

        if sum_outputs > sum_inputs {
            return Err(CheckError::InsufficientFunds {
                inputs: sum_inputs,
                outputs: sum_outputs,
            });
        }

        let fee = sum_inputs - sum_outputs;

        // --- новые купюры не должны конфликтовать ---
        let mut created = Vec::with_capacity(tx.outputs.len());

        for (index, output) in tx.outputs.iter().enumerate() {
            let index = u32::try_from(index).map_err(|_| CheckError::TooManyOutputs)?;
            let outpoint = OutPoint { txid: id, index };

            if self.entries.contains_key(&outpoint) {
                return Err(CheckError::OutputAlreadyExists(outpoint));
            }

            created.push((
                outpoint,
                UtxoEntry {
                    value: output.value,
                    pubkey: output.pubkey,
                    height: spend_height,
                    is_coinbase: false,
                },
            ));
        }

        Ok(CheckedTx {
            txid: id,
            spent,
            created,
            fee,
        })
    }

    /// Применить проверенное. Провалиться не может.
    pub fn apply(&mut self, checked: CheckedTx) -> UndoTx {
        let CheckedTx {
            txid,
            spent,
            created,
            fee,
        } = checked;

        for (outpoint, _) in &spent {
            self.entries.remove(outpoint);
        }

        let mut created_points = Vec::with_capacity(created.len());
        for (outpoint, entry) in created {
            created_points.push(outpoint);
            self.entries.insert(outpoint, entry);
        }

        UndoTx {
            txid,
            spent,
            created: created_points,
            fee,
        }
    }

    /// Откат.
    pub fn revert(&mut self, undo: &UndoTx) {
        for outpoint in &undo.created {
            self.entries.remove(outpoint);
        }
        for (outpoint, entry) in &undo.spent {
            self.entries.insert(*outpoint, entry.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::primitives::OutPoint;

    #[test]
    fn empty_set_works() {
        let set = UtxoSet::default();
        let point = OutPoint {
            txid: [0u8; 32],
            index: 0,
        };

        assert!(set.get(&point).is_none());
        assert_eq!(set.len(), 0);
        assert!(set.is_empty());
        assert_eq!(set.total_value(), 0);
    }
}

#[cfg(test)]
mod tests_2 {
    use super::*;
    use crate::crypto::keys::generate_keypair;
    use crate::crypto::sign::sign_input;
    use crate::primitives::{TxInput, TxOutput};
    use ed25519_dalek::SigningKey;

    fn setup() -> (UtxoSet, OutPoint, SigningKey, SigningKey) {
        let alice = generate_keypair();
        let bob = generate_keypair();
        let op = OutPoint {
            txid: [1u8; 32],
            index: 0,
        };

        let set = UtxoSet::from_genesis(vec![(
            op,
            UtxoEntry {
                value: 100,
                pubkey: alice.verifying_key().to_bytes(),
                height: 0,
                is_coinbase: false,
            },
        )])
        .unwrap();

        (set, op, alice, bob)
    }

    fn spend(
        set: &UtxoSet,
        op: OutPoint,
        alice: &SigningKey,
        bob: &SigningKey,
        amount: u64,
        change: u64,
    ) -> Transaction {
        let mut tx = Transaction {
            version: 1,
            chain_id: CHAIN_ID,
            inputs: vec![TxInput {
                prevout: op,
                pubkey: [0u8; 32],
                signature: [0u8; 64],
            }],
            outputs: vec![
                TxOutput {
                    value: amount,
                    pubkey: bob.verifying_key().to_bytes(),
                },
                TxOutput {
                    value: change,
                    pubkey: alice.verifying_key().to_bytes(),
                },
            ],
        };

        let entry = set.get(&op).unwrap();
        sign_input(&mut tx, 0, entry, alice).unwrap();
        tx
    }

    #[test]
    fn happy_path_and_revert() {
        let (mut set, op, alice, bob) = setup();
        let tx = spend(&set, op, &alice, &bob, 70, 29);

        let checked = set.check(&tx, 1).unwrap();
        assert_eq!(checked.fee(), 1);

        let undo = set.apply(checked);
        assert!(set.get(&op).is_none());
        assert_eq!(set.len(), 2);
        assert_eq!(set.total_value(), 99);

        set.revert(&undo);
        assert_eq!(set.total_value(), 100);
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn double_spend_rejected() {
        let (mut set, op, alice, bob) = setup();
        let tx = spend(&set, op, &alice, &bob, 70, 29);

        let checked = set.check(&tx, 1).unwrap();
        set.apply(checked);

        assert!(matches!(set.check(&tx, 1), Err(CheckError::MissingUtxo(_))));
    }

    #[test]
    fn tampered_amount_rejected() {
        let (set, op, alice, bob) = setup();
        let mut tx = spend(&set, op, &alice, &bob, 70, 29);
        tx.outputs[0].value = 99;

        assert!(matches!(set.check(&tx, 1), Err(CheckError::BadSignature)));
    }

    #[test]
    fn wrong_chain_rejected() {
        let (set, op, alice, bob) = setup();
        let mut tx = spend(&set, op, &alice, &bob, 70, 29);
        tx.chain_id = 999;

        assert!(matches!(set.check(&tx, 1), Err(CheckError::WrongChain)));
    }

    #[test]
    fn failed_check_leaves_state_untouched() {
        let (set, op, alice, bob) = setup();
        let before = set.clone();

        let tx = spend(&set, op, &alice, &bob, 200, 29);
        assert!(set.check(&tx, 1).is_err());
        assert_eq!(set, before);
    }

    #[test]
    fn immature_coinbase_rejected() {
        let alice = generate_keypair();
        let bob = generate_keypair();
        let op = OutPoint {
            txid: [2u8; 32],
            index: 0,
        };

        let set = UtxoSet::from_genesis(vec![(
            op,
            UtxoEntry {
                value: 100,
                pubkey: alice.verifying_key().to_bytes(),
                height: 10,
                is_coinbase: true,
            },
        )])
        .unwrap();

        let tx = spend(&set, op, &alice, &bob, 70, 29);

        assert!(matches!(
            set.check(&tx, 109),
            Err(CheckError::ImmatureCoinbase { .. })
        ));
        assert!(set.check(&tx, 110).is_ok());
    }
}
