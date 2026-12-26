use std::collections::{BTreeMap, BTreeSet};

use crate::consensus::economics::subsidy;
use crate::consensus::pow::check_pow;
use crate::crypto::sign::{SignError, is_valid_pubkey, verify_input};
use crate::primitives::{Block, BlockHeader, CHAIN_ID, OutPoint, Transaction, UtxoEntry};
use crate::serialize::block::{block_hash, block_roots, coinbase_txid};
use crate::serialize::txid::txid;

use super::{
    COINBASE_MATURITY, CheckError, CheckedBlock, CheckedTx, MAX_BLOCK_TXS, MAX_INPUTS, MAX_OUTPUTS,
    UndoBlock, UndoTx,
};

/// Набор всех непотраченных купюр сети.
///
/// Инварианты:
/// - BTreeMap, не HashMap: порядок детерминирован
/// - entries приватный: снаружи нельзя подложить купюру
/// - деньги меняются только через apply / apply_block
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct UtxoSet {
    entries: BTreeMap<OutPoint, UtxoEntry>,
}

impl UtxoSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Начальное состояние сети. Единственный легальный способ создать
    /// деньги помимо coinbase.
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

    /// Сумма всех купюр. В u128, чтобы сумма сама не переполнилась.
    pub fn total_value(&self) -> u128 {
        self.entries.values().map(|entry| entry.value as u128).sum()
    }

    /// Сумма купюр, принадлежащих pubkey.
    /// Это view-метод, не консенсус.
    pub fn balance_of(&self, pubkey: &[u8; 32]) -> u128 {
        self.entries
            .values()
            .filter(|entry| &entry.pubkey == pubkey)
            .map(|entry| entry.value as u128)
            .sum()
    }

    /// Все купюры, принадлежащие pubkey.
    /// Нужно кошельку для выбора входов.
    pub fn utxos_of(&self, pubkey: &[u8; 32]) -> Vec<(OutPoint, UtxoEntry)> {
        self.entries
            .iter()
            .filter(|(_, entry)| &entry.pubkey == pubkey)
            .map(|(outpoint, entry)| (*outpoint, entry.clone()))
            .collect()
    }

    // ==================== ТРАНЗАКЦИИ ====================

    /// Все проверки транзакции. Состояние НЕ меняется (&self).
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

    /// Применить проверенную транзакцию. Провалиться не может.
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

    /// Откат транзакции.
    pub fn revert(&mut self, undo: &UndoTx) {
        for outpoint in &undo.created {
            self.entries.remove(outpoint);
        }
        for (outpoint, entry) in &undo.spent {
            self.entries.insert(*outpoint, entry.clone());
        }
    }

    // ==================== БЛОКИ ====================

    /// Применить план к черновику, не потребляя CheckedTx.
    /// Нужно только внутри check_block.
    fn simulate(&mut self, checked: &CheckedTx) {
        for (outpoint, _) in &checked.spent {
            self.entries.remove(outpoint);
        }
        for (outpoint, entry) in &checked.created {
            self.entries.insert(*outpoint, entry.clone());
        }
    }

    /// Все проверки блока. Состояние НЕ меняется.
    ///
    /// parent приходит извне: UtxoSet не хранит цепочку блоков.
    /// None означает genesis.
    pub fn check_block(
        &self,
        block: &Block,
        parent: Option<&BlockHeader>,
    ) -> Result<CheckedBlock, CheckError> {
        let header = &block.header;

        // --- заголовок: дешёвое вперёд ---
        if header.version != 1 {
            return Err(CheckError::UnsupportedVersion);
        }

        if !check_pow(header) {
            return Err(CheckError::BadPow);
        }

        match parent {
            Some(parent_header) => {
                let expected = parent_header
                    .height
                    .checked_add(1)
                    .ok_or(CheckError::Overflow)?;

                if header.height != expected {
                    return Err(CheckError::BadHeight {
                        expected,
                        got: header.height,
                    });
                }

                if header.prev_hash != block_hash(parent_header) {
                    return Err(CheckError::BadPrevHash);
                }
            }
            None => {
                if header.height != 0 {
                    return Err(CheckError::BadHeight {
                        expected: 0,
                        got: header.height,
                    });
                }

                if header.prev_hash != [0u8; 32] {
                    return Err(CheckError::BadPrevHash);
                }
            }
        }

        // --- coinbase: структура ---
        let coinbase = &block.coinbase;

        if coinbase.version != 1 {
            return Err(CheckError::UnsupportedVersion);
        }

        if coinbase.chain_id != CHAIN_ID {
            return Err(CheckError::WrongChain);
        }

        if coinbase.height != header.height {
            return Err(CheckError::BadCoinbaseHeight {
                block: header.height,
                coinbase: coinbase.height,
            });
        }

        if coinbase.outputs.is_empty() {
            return Err(CheckError::EmptyCoinbase);
        }

        if block.transactions.len() > MAX_BLOCK_TXS {
            return Err(CheckError::TooManyTransactions);
        }

        // --- тело должно соответствовать заголовку ---
        let (merkle, witness) = block_roots(block);

        if merkle != header.merkle_root {
            return Err(CheckError::BadMerkleRoot);
        }

        if witness != header.witness_root {
            return Err(CheckError::BadWitnessRoot);
        }

        // --- coinbase: выходы ---
        let cb_id = coinbase_txid(coinbase);
        let mut coinbase_outputs = Vec::with_capacity(coinbase.outputs.len());
        let mut claimed: u64 = 0;

        for (index, output) in coinbase.outputs.iter().enumerate() {
            if output.value == 0 {
                return Err(CheckError::ZeroOutput);
            }

            if !is_valid_pubkey(&output.pubkey) {
                return Err(CheckError::BadOutputPubkey);
            }

            claimed = claimed
                .checked_add(output.value)
                .ok_or(CheckError::Overflow)?;

            let index = u32::try_from(index).map_err(|_| CheckError::TooManyOutputs)?;
            let outpoint = OutPoint { txid: cb_id, index };

            if self.entries.contains_key(&outpoint) {
                return Err(CheckError::OutputAlreadyExists(outpoint));
            }

            coinbase_outputs.push((
                outpoint,
                UtxoEntry {
                    value: output.value,
                    pubkey: output.pubkey,
                    height: header.height,
                    is_coinbase: true,
                },
            ));
        }

        // --- черновик: tx может тратить выход предыдущей tx этого же блока ---
        let mut scratch = self.clone();

        for (outpoint, entry) in &coinbase_outputs {
            scratch.entries.insert(*outpoint, entry.clone());
        }

        let mut txs = Vec::with_capacity(block.transactions.len());
        let mut fees: u64 = 0;

        for tx in &block.transactions {
            let checked = scratch.check(tx, header.height)?;

            fees = fees
                .checked_add(checked.fee())
                .ok_or(CheckError::Overflow)?;

            scratch.simulate(&checked);
            txs.push(checked);
        }

        // --- экономика: главный лимит ---
        let allowed = subsidy(header.height)
            .checked_add(fees)
            .ok_or(CheckError::Overflow)?;

        if claimed > allowed {
            return Err(CheckError::CoinbaseTooLarge { claimed, allowed });
        }

        Ok(CheckedBlock {
            hash: block_hash(header),
            height: header.height,
            coinbase_outputs,
            txs,
        })
    }

    /// Применить проверенный блок. Провалиться не может.
    pub fn apply_block(&mut self, checked: CheckedBlock) -> UndoBlock {
        let CheckedBlock {
            hash,
            height,
            coinbase_outputs,
            txs,
        } = checked;

        let mut coinbase_outpoints = Vec::with_capacity(coinbase_outputs.len());

        for (outpoint, entry) in coinbase_outputs {
            coinbase_outpoints.push(outpoint);
            self.entries.insert(outpoint, entry);
        }

        let mut tx_undos = Vec::with_capacity(txs.len());

        for tx in txs {
            tx_undos.push(self.apply(tx));
        }

        UndoBlock {
            hash,
            height,
            coinbase_outpoints,
            tx_undos,
        }
    }

    /// Откат блока. Порядок ОБРАТНЫЙ: сначала транзакции, потом coinbase.
    pub fn revert_block(&mut self, undo: &UndoBlock) {
        for tx_undo in undo.tx_undos.iter().rev() {
            self.revert(tx_undo);
        }

        for outpoint in &undo.coinbase_outpoints {
            self.entries.remove(outpoint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::keys::generate_keypair;
    use crate::crypto::sign::sign_input;
    use crate::primitives::{CoinbaseTx, TxInput, TxOutput};
    use ed25519_dalek::SigningKey;

    fn miner_pubkey() -> [u8; 32] {
        generate_keypair().verifying_key().to_bytes()
    }

    /// Собирает блок с валидными корнями и лёгким target.
    fn block_with(
        height: u32,
        prev_hash: [u8; 32],
        coinbase_value: u64,
        miner: [u8; 32],
        transactions: Vec<Transaction>,
    ) -> Block {
        let mut block = Block {
            header: BlockHeader {
                version: 1,
                height,
                prev_hash,
                timestamp: 0,
                merkle_root: [0u8; 32],
                witness_root: [0u8; 32],
                target: [0xFFu8; 32], // только для тестов: любой хеш проходит
                nonce: 0,
            },
            coinbase: CoinbaseTx {
                version: 1,
                chain_id: CHAIN_ID,
                height,
                extra_nonce: 0,
                outputs: vec![TxOutput {
                    value: coinbase_value,
                    pubkey: miner,
                }],
            },
            transactions,
        };

        let (merkle, witness) = block_roots(&block);
        block.header.merkle_root = merkle;
        block.header.witness_root = witness;

        block
    }

    fn coinbase_block(height: u32, prev_hash: [u8; 32], value: u64, miner: [u8; 32]) -> Block {
        block_with(height, prev_hash, value, miner, vec![])
    }

    fn signed_spend(
        set: &UtxoSet,
        prevout: OutPoint,
        sender: &SigningKey,
        recipient: &SigningKey,
        amount: u64,
        change: u64,
    ) -> Transaction {
        let mut tx = Transaction {
            version: 1,
            chain_id: CHAIN_ID,
            inputs: vec![TxInput {
                prevout,
                pubkey: [0u8; 32],
                signature: [0u8; 64],
            }],
            outputs: vec![
                TxOutput {
                    value: amount,
                    pubkey: recipient.verifying_key().to_bytes(),
                },
                TxOutput {
                    value: change,
                    pubkey: sender.verifying_key().to_bytes(),
                },
            ],
        };

        let entry = set.get(&prevout).expect("funding utxo must exist");
        sign_input(&mut tx, 0, entry, sender).expect("signing must succeed");
        tx
    }

    #[test]
    fn empty_set_works() {
        let set = UtxoSet::new();
        let point = OutPoint {
            txid: [0u8; 32],
            index: 0,
        };

        assert!(set.get(&point).is_none());
        assert_eq!(set.len(), 0);
        assert!(set.is_empty());
        assert_eq!(set.total_value(), 0);
    }

    #[test]
    fn genesis_coinbase_applies() {
        let mut set = UtxoSet::new();
        let block = coinbase_block(0, [0u8; 32], subsidy(0), miner_pubkey());

        let checked = set.check_block(&block, None).expect("valid genesis");
        assert_eq!(checked.height(), 0);
        assert_eq!(checked.tx_count(), 0);

        set.apply_block(checked);

        assert_eq!(set.len(), 1);
        assert_eq!(set.total_value(), subsidy(0) as u128);
    }

    #[test]
    fn coinbase_too_large_rejected() {
        let set = UtxoSet::new();
        let before = set.clone();

        let block = coinbase_block(0, [0u8; 32], subsidy(0) + 1, miner_pubkey());

        assert!(matches!(
            set.check_block(&block, None),
            Err(CheckError::CoinbaseTooLarge { .. })
        ));
        assert_eq!(set, before);
    }

    #[test]
    fn revert_block_restores_state() {
        let mut set = UtxoSet::new();
        let before = set.clone();

        let block = coinbase_block(0, [0u8; 32], subsidy(0), miner_pubkey());
        let checked = set.check_block(&block, None).expect("valid");
        let undo = set.apply_block(checked);

        set.revert_block(&undo);
        assert_eq!(set, before);
    }

    #[test]
    fn bad_height_rejected() {
        let set = UtxoSet::new();
        let block = coinbase_block(5, [0u8; 32], subsidy(5), miner_pubkey());

        assert!(matches!(
            set.check_block(&block, None),
            Err(CheckError::BadHeight {
                expected: 0,
                got: 5
            })
        ));
    }

    #[test]
    fn tampered_body_rejected() {
        let set = UtxoSet::new();
        let mut block = coinbase_block(0, [0u8; 32], subsidy(0), miner_pubkey());

        // меняем тело, не пересчитав корни
        block.coinbase.outputs[0].value = 1;

        assert!(matches!(
            set.check_block(&block, None),
            Err(CheckError::BadMerkleRoot)
        ));
    }

    #[test]
    fn two_blocks_chain_and_revert() {
        let mut set = UtxoSet::new();
        let miner = miner_pubkey();

        let b0 = coinbase_block(0, [0u8; 32], subsidy(0), miner);
        let c0 = set.check_block(&b0, None).expect("block 0");
        let u0 = set.apply_block(c0);

        let b1 = coinbase_block(1, block_hash(&b0.header), subsidy(1), miner);
        let c1 = set.check_block(&b1, Some(&b0.header)).expect("block 1");
        let u1 = set.apply_block(c1);

        assert_eq!(set.total_value(), (subsidy(0) + subsidy(1)) as u128);

        set.revert_block(&u1);
        assert_eq!(set.total_value(), subsidy(0) as u128);

        set.revert_block(&u0);
        assert!(set.is_empty());
    }

    #[test]
    fn block_with_transaction_pays_fee_to_miner() {
        let alice = generate_keypair();
        let bob = generate_keypair();
        let miner = miner_pubkey();

        let funding = OutPoint {
            txid: [7u8; 32],
            index: 0,
        };

        let mut set = UtxoSet::from_genesis(vec![(
            funding,
            UtxoEntry {
                value: 100,
                pubkey: alice.verifying_key().to_bytes(),
                height: 0,
                is_coinbase: false,
            },
        )])
        .expect("genesis");

        // 100 -> 70 Bob + 29 Alice, комиссия 1
        let tx = signed_spend(&set, funding, &alice, &bob, 70, 29);

        let block = block_with(0, [0u8; 32], subsidy(0) + 1, miner, vec![tx]);

        let checked = set.check_block(&block, None).expect("valid block");
        assert_eq!(checked.tx_count(), 1);

        let undo = set.apply_block(checked);

        // 100 было, 1 ушло в комиссию, coinbase вернул subsidy + 1
        assert_eq!(set.total_value(), 100 + subsidy(0) as u128);
        assert!(set.get(&funding).is_none());

        set.revert_block(&undo);
        assert_eq!(set.total_value(), 100);
        assert!(set.get(&funding).is_some());
    }

    #[test]
    fn immature_coinbase_rejected() {
        let miner = generate_keypair();
        let recipient = generate_keypair();

        let mut set = UtxoSet::new();
        let block = coinbase_block(0, [0u8; 32], subsidy(0), miner.verifying_key().to_bytes());
        let checked = set.check_block(&block, None).expect("valid");
        set.apply_block(checked);

        let cb_point = OutPoint {
            txid: coinbase_txid(&block.coinbase),
            index: 0,
        };

        let tx = signed_spend(&set, cb_point, &miner, &recipient, subsidy(0) - 1, 1);

        assert!(matches!(
            set.check(&tx, 99),
            Err(CheckError::ImmatureCoinbase { .. })
        ));
    }
}
