use std::collections::BTreeMap;
use std::io::{self, Write};

use funtix::consensus::economics::{subsidy, MIN_UNITS_PER_FNT};
use funtix::consensus::pow::mine as mine_header;
use funtix::crypto::keys::generate_keypair;
use funtix::crypto::sign::sign_input;
use funtix::primitives::{
    Block, BlockHeader, CoinbaseTx, OutPoint, Transaction, TxInput, TxOutput, UtxoEntry, CHAIN_ID,
};
use funtix::serialize::block::{block_hash, block_roots};
use funtix::serialize::txid::txid;
use funtix::state::{UtxoSet, COINBASE_MATURITY};

const DEFAULT_FEE: u64 = MIN_UNITS_PER_FNT; // 1 FNT, для локального теста

struct Node {
    utxo: UtxoSet,
    wallets: BTreeMap<String, ed25519_dalek::SigningKey>,
    blocks: Vec<Block>,
    mempool: Vec<Transaction>,
}

impl Node {
    fn new() -> Self {
        let alice = generate_keypair();
        let alice_pk = alice.verifying_key().to_bytes();

        let funding = OutPoint {
            txid: [1u8; 32],
            index: 0,
        };

        let utxo = UtxoSet::from_genesis(vec![(
            funding,
            UtxoEntry {
                value: 100 * MIN_UNITS_PER_FNT,
                pubkey: alice_pk,
                height: 0,
                is_coinbase: false,
            },
        )])
        .expect("genesis");

        let mut wallets = BTreeMap::new();
        wallets.insert("alice".to_string(), alice);

        Self {
            utxo,
            wallets,
            blocks: Vec::new(),
            mempool: Vec::new(),
        }
    }

    fn key(&self, name: &str) -> Result<&ed25519_dalek::SigningKey, String> {
        self.wallets
            .get(name)
            .ok_or_else(|| format!("no wallet: {name}"))
    }

    fn send(&mut self, from: &str, to: &str, amount_fnt: u64) -> Result<[u8; 32], String> {
        let amount = amount_fnt
            .checked_mul(MIN_UNITS_PER_FNT)
            .ok_or("amount overflow")?;

        let needed = amount.checked_add(DEFAULT_FEE).ok_or("overflow")?;

        let sender = self.key(from)?;
        let sender_pk = sender.verifying_key().to_bytes();
        let recipient_pk = self.key(to)?.verifying_key().to_bytes();

        let next_height = self.blocks.len() as u32;

        let mut selected = Vec::new();
        let mut sum: u64 = 0;

        for (outpoint, entry) in self.utxo.utxos_of(&sender_pk) {
            let spendable = !entry.is_coinbase
                || entry.height.saturating_add(COINBASE_MATURITY) <= next_height;

            if !spendable {
                continue;
            }

            sum = sum.checked_add(entry.value).ok_or("overflow")?;
            selected.push((outpoint, entry));

            if sum >= needed {
                break;
            }
        }

        if sum < needed {
            return Err(format!("insufficient funds: have {sum}, need {needed}"));
        }

        let change = sum - needed;

        let mut outputs = vec![TxOutput {
            value: amount,
            pubkey: recipient_pk,
        }];

        if change > 0 {
            outputs.push(TxOutput {
                value: change,
                pubkey: sender_pk,
            });
        }

        let mut tx = Transaction {
            version: 1,
            chain_id: CHAIN_ID,
            inputs: selected
                .iter()
                .map(|(outpoint, _)| TxInput {
                    prevout: *outpoint,
                    pubkey: sender_pk,
                    signature: [0u8; 64],
                })
                .collect(),
            outputs,
        };

        for (index, (_, entry)) in selected.iter().enumerate() {
            sign_input(&mut tx, index, entry, sender).map_err(|e| format!("{e:?}"))?;
        }

        let id = txid(&tx);
        self.mempool.push(tx);

        Ok(id)
    }

    fn mine(&mut self, miner: &str) -> Result<Block, String> {
        let miner_pk = self.key(miner)?.verifying_key().to_bytes();

        let height = self.blocks.len() as u32;
        let parent = self.blocks.last().map(|b| &b.header);
        let prev_hash = parent.map(block_hash).unwrap_or([0u8; 32]);

        let txs = self.mempool.clone();

        // Считаем комиссии на черновике.
        let mut scratch = self.utxo.clone();
        let mut fees: u64 = 0;

        for tx in &txs {
            let checked = scratch.check(tx, height).map_err(|e| format!("{e:?}"))?;
            fees = fees.checked_add(checked.fee()).ok_or("overflow")?;
            scratch.apply(checked);
        }

        let reward = subsidy(height).checked_add(fees).ok_or("overflow")?;

        let mut block = Block {
            header: BlockHeader {
                version: 1,
                height,
                prev_hash,
                timestamp: 0,
                merkle_root: [0u8; 32],
                witness_root: [0u8; 32],
                target: [0xFFu8; 32], // только локально
                nonce: 0,
            },
            coinbase: CoinbaseTx {
                version: 1,
                chain_id: CHAIN_ID,
                height,
                extra_nonce: 0,
                outputs: vec![TxOutput {
                    value: reward,
                    pubkey: miner_pk,
                }],
            },
            transactions: txs,
        };

        let (merkle, witness) = block_roots(&block);
        block.header.merkle_root = merkle;
        block.header.witness_root = witness;

        if !mine_header(&mut block.header, 1_000_000) {
            return Err("mining failed".to_string());
        }

        let checked = self
            .utxo
            .check_block(&block, parent)
            .map_err(|e| format!("{e:?}"))?;

        self.utxo.apply_block(checked);
        self.blocks.push(block.clone());
        self.mempool.clear();

        Ok(block)
    }
}

fn fmt_fnt(units: u128) -> String {
    let min = MIN_UNITS_PER_FNT as u128;
    format!("{}.{:08} FNT", units / min, units % min)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let mut node = Node::new();

    println!("Funtix local sandbox. Команды: help");
    println!("Старт: alice имеет 100 FNT genesis-купюрой.");

    loop {
        print!("funtix> ");
        io::stdout().flush().unwrap();

        let mut line = String::new();
        if io::stdin().read_line(&mut line).unwrap() == 0 {
            break;
        }

        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        match parts[0] {
            "help" => {
                println!("new <name>");
                println!("address <name>");
                println!("balance <name>");
                println!("send <from> <to> <amount_fnt>");
                println!("mine <miner>");
                println!("mempool");
                println!("tip");
                println!("exit");
            }

            "new" => {
                if parts.len() != 2 {
                    println!("usage: new <name>");
                    continue;
                }

                let key = generate_keypair();
                let pk = key.verifying_key().to_bytes();
                node.wallets.insert(parts[1].to_string(), key);
                println!("created {} ({})", parts[1], hex(&pk));
            }

            "address" => {
                if parts.len() != 2 {
                    println!("usage: address <name>");
                    continue;
                }

                match node.key(parts[1]) {
                    Ok(key) => println!("{}", hex(&key.verifying_key().to_bytes())),
                    Err(e) => println!("{e}"),
                }
            }

            "balance" => {
                if parts.len() != 2 {
                    println!("usage: balance <name>");
                    continue;
                }

                match node.key(parts[1]) {
                    Ok(key) => {
                        let pk = key.verifying_key().to_bytes();
                        let units = node.utxo.balance_of(&pk);
                        println!("{} = {} ({units} min units)", parts[1], fmt_fnt(units));
                    }
                    Err(e) => println!("{e}"),
                }
            }

            "send" => {
                if parts.len() != 4 {
                    println!("usage: send <from> <to> <amount_fnt>");
                    continue;
                }

                let amount = match parts[3].parse::<u64>() {
                    Ok(v) => v,
                    Err(_) => {
                        println!("amount must be integer FNT");
                        continue;
                    }
                };

                match node.send(parts[1], parts[2], amount) {
                    Ok(id) => println!("queued tx {}", hex(&id)),
                    Err(e) => println!("{e}"),
                }
            }

            "mine" => {
                if parts.len() != 2 {
                    println!("usage: mine <miner>");
                    continue;
                }

                match node.mine(parts[1]) {
                    Ok(block) => {
                        println!(
                            "mined block {} hash {}",
                            block.header.height,
                            hex(&block_hash(&block.header))
                        );
                        println!("txs: {}", block.transactions.len());
                    }
                    Err(e) => println!("{e}"),
                }
            }

            "mempool" => {
                println!("pending: {}", node.mempool.len());
                for tx in &node.mempool {
                    println!("  {}", hex(&txid(tx)));
                }
            }

            "tip" => match node.blocks.last() {
                Some(block) => {
                    println!(
                        "height {} hash {}",
                        block.header.height,
                        hex(&block_hash(&block.header))
                    );
                }
                None => println!("no blocks yet"),
            },

            "exit" | "quit" => break,

            _ => println!("unknown command, try help"),
        }
    }
}
