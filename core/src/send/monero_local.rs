//! Device-local Monero scanning and CLSAG/Bulletproof+ signing.
//! Only public daemon requests cross the transport; keys and scan results stay local.

use crate::api::monero_daemon_rpc::Daemon;
use crate::derivation::monero::ViewKeys;
use crate::send::error::SendError;
use monero_wallet::{
    OutputWithDecoys, Scanner, ViewPair, WalletOutput,
    address::{MoneroAddress, SubaddressIndex},
    ed25519::{Point, Scalar},
    interface::prelude::*,
    ringct::RctType,
    send::{Change, SignableTransaction},
    transaction::{Input, Timelock},
};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// wallet2's default subaddress lookahead (`--subaddress-lookahead 50:200`):
/// how many accounts past the highest one used, and addresses past each
/// account's highest used, a scan watches.
pub(crate) const LOOKAHEAD_ACCOUNTS: u32 = 50;
pub(crate) const LOOKAHEAD_ADDRESSES: u32 = 200;

#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub(crate) struct LocalOutput {
    pub encoded: String,
    /// `None` for a wallet scanned without its spend key, which cannot
    /// know it.
    pub key_image: Option<String>,
    pub received_height: u64,
    pub spent: bool,
}
#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub(crate) struct LocalTransfer {
    pub txid: String,
    pub timestamp: u64,
    pub amount_piconeros: u64,
    pub fee_piconeros: u64,
    pub is_incoming: bool,
    pub block_height: u64,
}
#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub(crate) struct LocalWallet {
    pub wallet_id: String,
    #[zeroize(skip)]
    pub chain_id: crate::registry::Chain,
    pub sender: String,
    pub restore_height: u64,
    pub next_height: u64,
    pub timestamps: Vec<u64>,
    pub last_hash: Option<[u8; 32]>,
    pub target_height: u64,
    pub outputs: Vec<LocalOutput>,
    pub transfers: Vec<LocalTransfer>,
    /// Each account's highest address index an output arrived at, its
    /// primary address being 0: what the scan's lookahead is counted from,
    /// so the subaddresses it watches survive a restart.
    #[zeroize(skip)]
    #[serde(default)]
    pub used_subaddresses: std::collections::BTreeMap<u32, u32>,
    /// The transfers the daemon's pool held for the wallet at the last
    /// sync that reached the tip, each with block height 0 and the time it
    /// was first seen: credits to the wallet's subaddresses, and spends of
    /// its outputs where it knows their key images.
    #[serde(default)]
    pub pool: Vec<LocalTransfer>,
    /// The key images of the wallet's outputs the pool's transactions
    /// spend, which it spends no more.
    #[serde(default)]
    pub pool_spent: Vec<String>,
    /// The key images a view-only wallet imported, by the key of the
    /// output each belongs to: what its scan gives each output it finds,
    /// so it sees them spent.
    #[zeroize(skip)]
    #[serde(default)]
    pub imported_key_images: std::collections::BTreeMap<String, String>,
}
/// The subaddresses a scan watches: each account's addresses below the
/// bound it maps to.
type Window = std::collections::BTreeMap<u32, u32>;

impl LocalWallet {
    pub fn unlocked(&self) -> Result<Vec<WalletOutput>, SendError> {
        let mut timestamps = self.timestamps.clone();
        timestamps.sort_unstable();
        let chain_time = timestamps.get(timestamps.len() / 2).copied().unwrap_or(0);
        self.outputs
            .iter()
            .filter(|o| {
                !o.spent
                    && o.received_height.saturating_add(10) <= self.next_height
                    && !o
                        .key_image
                        .as_ref()
                        .is_some_and(|image| self.pool_spent.contains(image))
            })
            .map(|o| {
                WalletOutput::read(
                    &mut hex::decode(&o.encoded)
                        .map_err(SendError::invalid)?
                        .as_slice(),
                )
                .map_err(SendError::invalid)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(|outputs| {
                outputs
                    .into_iter()
                    .filter(|o| match o.additional_timelock() {
                        Timelock::None => true,
                        Timelock::Block(height) => (height as u64) < self.next_height,
                        Timelock::Time(time) => time <= chain_time,
                    })
                    .collect()
            })
            .map_err(SendError::invalid)
    }

    pub fn balance(&self) -> Result<u64, SendError> {
        self.unlocked()?.iter().try_fold(0u64, |sum, o| {
            sum.checked_add(o.commitment().amount)
                .ok_or_else(|| SendError::invalid("Monero balance overflow"))
        })
    }

    /// Start the scan over from the restore height. Imported key images
    /// stay.
    pub(crate) fn reset(&mut self) {
        self.outputs.clear();
        self.transfers.clear();
        self.timestamps.clear();
        self.used_subaddresses.clear();
        self.pool.clear();
        self.pool_spent.clear();
        self.next_height = self.restore_height;
        self.last_hash = None;
    }

    /// wallet2's lookahead past what was used: `LOOKAHEAD_ACCOUNTS`
    /// accounts past the highest used, and in each `LOOKAHEAD_ADDRESSES`
    /// addresses past its highest used — in account 0 past `handed_out`
    /// too, the receive index the wallet last gave out.
    fn window(&self, handed_out: u32) -> Window {
        let past = |used: Option<u32>| used.map_or(0, |used| used.saturating_add(1));
        let accounts = past(self.used_subaddresses.keys().next_back().copied())
            .saturating_add(LOOKAHEAD_ACCOUNTS);
        (0..accounts)
            .map(|account| {
                let mut bound = past(self.used_subaddresses.get(&account).copied());
                if account == 0 {
                    bound = bound.max(handed_out);
                }
                (account, bound.saturating_add(LOOKAHEAD_ADDRESSES))
            })
            .collect()
    }
}

/// Register on `scanner` the subaddresses `to` holds and `from` does not.
fn register(scanner: &mut Scanner, from: &Window, to: &Window) {
    for (&account, &bound) in to {
        for address in from.get(&account).copied().unwrap_or(0)..bound {
            if let Some(index) = SubaddressIndex::new(account, address) {
                scanner.register_subaddress(index);
            }
        }
    }
}

pub(crate) fn keys(private: &str) -> Result<(Zeroizing<Scalar>, ViewPair), SendError> {
    let raw = Zeroizing::new(hex::decode(private)?);
    if raw.len() != 64 {
        return Err(SendError::Invalid(
            "Monero signing identity must contain spend and view keys".into(),
        ));
    }
    let spend = Scalar::read(&mut &raw[..32]).map_err(SendError::invalid)?;
    let view = Scalar::read(&mut &raw[32..]).map_err(SendError::invalid)?;
    let spend_point = curve25519_dalek::constants::ED25519_BASEPOINT_TABLE * &spend.into();
    Ok((
        Zeroizing::new(spend),
        ViewPair::new(Point::from(spend_point), Zeroizing::new(view))
            .map_err(SendError::invalid)?,
    ))
}

/// What a scan reads with: the wallet's view keys, and its spend key when
/// the wallet holds one. Without it no output's key image is known, so
/// neither is what the wallet spent.
pub(crate) struct ScanKeys {
    pub view: ViewKeys,
    pub spend: Option<Zeroizing<Scalar>>,
}

impl ScanKeys {
    /// A signing wallet's, from its spend and view keys in hex.
    pub(crate) fn signing(chain: crate::registry::Chain, private: &str) -> Result<Self, SendError> {
        let (spend, _) = keys(private)?;
        Ok(Self {
            view: ViewKeys::from_private(chain, private)?,
            spend: Some(spend),
        })
    }
}

/// Scan a bounded batch and account for spent outputs locally, never
/// querying key images. Every subaddress in wallet2's lookahead is watched;
/// a block whose outputs widen it is scanned again under the wider window.
pub(crate) async fn scan(
    wallet: &mut LocalWallet,
    rpc: &Daemon,
    keys: &ScanKeys,
    handed_out: u32,
    batch: u32,
) -> Result<(), SendError> {
    let target = rpc
        .latest_block_number()
        .await
        .map_err(SendError::invalid)? as u64;
    wallet.target_height = target
        .checked_add(1)
        .ok_or_else(|| SendError::Invalid("Monero height overflow".into()))?;
    // A wallet that holds its spend key now scans again what it scanned
    // without it: no output found then has a key image, so no spend of one
    // was seen.
    if keys.spend.is_some() && wallet.outputs.iter().any(|o| o.key_image.is_none()) {
        wallet.reset();
    }
    if wallet.last_hash.is_some() && wallet.next_height > wallet.target_height {
        wallet.reset();
    }
    if wallet.last_hash.is_some() {
        let previous = rpc
            .scannable_block_by_number((wallet.next_height - 1) as usize)
            .await
            .map_err(SendError::invalid)?;
        if Some(previous.block.hash()) != wallet.last_hash {
            wallet.reset();
        }
    }
    if wallet.next_height > wallet.target_height {
        return Err(SendError::Invalid(
            "Monero restore height is ahead of the chain".into(),
        ));
    }
    let end = wallet
        .next_height
        .saturating_add(u64::from(batch.clamp(1, 500)))
        .min(wallet.target_height);
    if end > wallet.next_height {
        scan_blocks(wallet, rpc, keys, handed_out, end).await?;
    }
    if wallet.next_height >= wallet.target_height {
        scan_pool(wallet, rpc, keys, handed_out).await?;
    } else {
        wallet.pool.clear();
        wallet.pool_spent.clear();
    }
    Ok(())
}

/// What `tx` spends of the wallet's unspent outputs: their sum, and their
/// key images.
fn debit(
    wallet: &LocalWallet,
    tx: &monero_wallet::transaction::Transaction<monero_wallet::transaction::Pruned>,
) -> Result<(u64, Vec<String>), SendError> {
    let mut debit = 0_u64;
    let mut images = Vec::new();
    for input in &tx.prefix().inputs {
        if let Input::ToKey { key_image, .. } = input {
            let image = hex::encode(key_image.to_bytes());
            if let Some(output) = wallet
                .outputs
                .iter()
                .find(|o| o.key_image.as_deref() == Some(image.as_str()) && !o.spent)
            {
                let output = WalletOutput::read(&mut hex::decode(&output.encoded)?.as_slice())
                    .map_err(SendError::invalid)?;
                debit = debit
                    .checked_add(output.commitment().amount)
                    .ok_or_else(|| SendError::Invalid("Monero debit overflow".into()))?;
                images.push(image);
            }
        }
    }
    Ok((debit, images))
}

fn fee_of(tx: &monero_wallet::transaction::Transaction<monero_wallet::transaction::Pruned>) -> u64 {
    match tx {
        monero_wallet::transaction::Transaction::V2 {
            proofs: Some(proofs),
            ..
        } => proofs.base.fee,
        _ => 0,
    }
}

/// A transaction's transfer for the wallet: what it received less what it
/// spent, or what left it net of its change and the fee.
fn transfer(
    txid: String,
    timestamp: u64,
    block_height: u64,
    credit: u64,
    debit: u64,
    fee: u64,
) -> Result<LocalTransfer, SendError> {
    Ok(LocalTransfer {
        txid,
        timestamp,
        block_height,
        is_incoming: credit >= debit,
        amount_piconeros: if credit >= debit {
            credit - debit
        } else {
            debit
                .checked_sub(credit)
                .and_then(|n| n.checked_sub(fee))
                .ok_or_else(|| SendError::Invalid("Invalid Monero net amount".into()))?
        },
        fee_piconeros: if debit > 0 { fee } else { 0 },
    })
}

/// Read the daemon's pool for what it pays the wallet and spends of it.
/// Its transactions are scanned as one block on top of the chain, which
/// gives them no output indexes: what they pay is shown, not spent.
async fn scan_pool(
    wallet: &mut LocalWallet,
    rpc: &Daemon,
    keys: &ScanKeys,
    handed_out: u32,
) -> Result<(), SendError> {
    use monero_wallet::block::{Block, BlockHeader};
    use monero_wallet::transaction::{Transaction, TransactionPrefix};
    let pool = crate::api::monero_daemon_rpc::pool_transactions(rpc)
        .await
        .map_err(SendError::invalid)?;
    let mut credits = std::collections::BTreeMap::<[u8; 32], u64>::new();
    if !pool.is_empty() {
        let miner = Transaction::V2 {
            prefix: TransactionPrefix {
                additional_timelock: Timelock::None,
                inputs: vec![Input::Gen(wallet.next_height as usize)],
                outputs: Vec::new(),
                extra: Vec::new(),
            },
            proofs: None,
        };
        let block = Block::new(
            BlockHeader {
                hardfork_version: 16,
                hardfork_signal: 16,
                timestamp: 0,
                previous: wallet.last_hash.unwrap_or([0; 32]),
                nonce: 0,
            },
            miner,
            pool.iter().map(|(hash, _)| *hash).collect(),
        )
        .ok_or_else(|| SendError::Internal("Monero pool block".into()))?;
        let mut scanner = Scanner::new(keys.view.pair()?);
        register(&mut scanner, &Window::new(), &wallet.window(handed_out));
        for output in scanner
            .scan(ScannableBlock {
                block,
                transactions: pool.iter().map(|(_, tx)| tx.clone()).collect(),
                output_index_for_first_ringct_output: Some(0),
            })
            .map_err(SendError::invalid)?
            .ignore_additional_timelock()
        {
            let credit = credits.entry(output.transaction()).or_default();
            *credit = credit
                .checked_add(output.commitment().amount)
                .ok_or_else(|| SendError::Invalid("Monero credit overflow".into()))?;
        }
    }
    let now = crate::store::now_unix() as u64;
    let mut transfers = Vec::new();
    let mut spent = Vec::new();
    for (hash, tx) in &pool {
        let credit = credits.get(hash).copied().unwrap_or(0);
        let (debit, images) = debit(wallet, tx)?;
        if credit == 0 && debit == 0 {
            continue;
        }
        let txid = hex::encode(hash);
        // A transaction keeps the time it was first seen in the pool.
        let seen = wallet
            .pool
            .iter()
            .find(|held| held.txid == txid)
            .map_or(now, |held| held.timestamp);
        transfers.push(transfer(txid, seen, 0, credit, debit, fee_of(tx))?);
        spent.extend(images);
    }
    wallet.pool = transfers;
    wallet.pool_spent = spent;
    Ok(())
}

/// Which of two outputs to one one-time key the wallet counts.
#[derive(Debug, PartialEq, Eq)]
enum Twin {
    /// The one it holds; the one found adds nothing.
    Held,
    /// The one found, in the held one's place, adding `credit`.
    Found { credit: u64 },
}

/// Of two outputs to one one-time key, only one can be spent, so the wallet
/// counts one: the larger, as wallet2 does, or the held one once it is
/// spent, which leaves the other unspendable. Counting both would show
/// funds that cannot move; refusing the block would stop the wallet's scan
/// at it for good, and anyone who has been paid by the wallet can make such
/// an output.
fn spendable_twin(held_spent: bool, held_amount: u64, found_amount: u64) -> Twin {
    if held_spent || found_amount <= held_amount {
        Twin::Held
    } else {
        Twin::Found {
            credit: found_amount - held_amount,
        }
    }
}

/// Scan the blocks from the wallet's next height up to `end`.
async fn scan_blocks(
    wallet: &mut LocalWallet,
    rpc: &Daemon,
    keys: &ScanKeys,
    handed_out: u32,
    end: u64,
) -> Result<(), SendError> {
    let pair = keys.view.pair()?;
    let blocks = rpc
        .contiguous_scannable_blocks(wallet.next_height as usize..=(end - 1) as usize)
        .await
        .map_err(SendError::invalid)?;
    let mut window = wallet.window(handed_out);
    let mut scanner = Scanner::new(pair);
    register(&mut scanner, &Window::new(), &window);
    for block in blocks {
        let height = block.block.number() as u64;
        if height != wallet.next_height
            || wallet
                .last_hash
                .is_some_and(|hash| hash != block.block.header.previous)
        {
            return Err(SendError::Invalid(
                "Monero scan chain is discontinuous".into(),
            ));
        }
        let hash = block.block.hash();
        wallet.timestamps.push(block.block.header.timestamp);
        if wallet.timestamps.len() > 60 {
            wallet.timestamps.remove(0);
        }
        let timestamp = block.block.header.timestamp;
        let mut transfers = std::collections::BTreeMap::<String, (u64, u64, u64)>::new();
        for (txid, tx) in block.block.transactions.iter().zip(&block.transactions) {
            let (debit, _) = debit(wallet, tx)?;
            if debit > 0 {
                transfers.insert(hex::encode(txid), (0, debit, fee_of(tx)));
            }
        }
        let spent: std::collections::HashSet<String> = block
            .transactions
            .iter()
            .flat_map(|t| t.prefix().inputs.iter())
            .filter_map(|input| match input {
                Input::ToKey { key_image, .. } => Some(hex::encode(key_image.to_bytes())),
                _ => None,
            })
            .collect();
        // The block's outputs, scanned again while what they were sent to
        // widens the window.
        let mut found: Vec<WalletOutput> = Vec::new();
        loop {
            for output in scanner
                .scan(block.clone())
                .map_err(SendError::invalid)?
                .ignore_additional_timelock()
            {
                if found.iter().any(|seen| {
                    seen.transaction() == output.transaction()
                        && seen.index_in_transaction() == output.index_in_transaction()
                }) {
                    continue;
                }
                let (account, address) = output
                    .subaddress()
                    .map_or((0, 0), |index| (index.account(), index.address()));
                let used = wallet.used_subaddresses.entry(account).or_insert(address);
                *used = (*used).max(address);
                found.push(output);
            }
            let wider = wallet.window(handed_out);
            if wider == window {
                break;
            }
            register(&mut scanner, &window, &wider);
            window = wider;
        }
        for output in found {
            let image = match keys.spend.as_ref() {
                Some(spend) => {
                    let offset: curve25519_dalek::scalar::Scalar = output.key_offset().into();
                    let spend_scalar: curve25519_dalek::scalar::Scalar = (**spend).into();
                    let scalar = Zeroizing::new(spend_scalar + offset);
                    let point: curve25519_dalek::EdwardsPoint =
                        Point::biased_hash(output.key().compress().to_bytes()).into();
                    Some(hex::encode((point * *scalar).compress().to_bytes()))
                }
                None => wallet
                    .imported_key_images
                    .get(&hex::encode(output.key().compress().to_bytes()))
                    .cloned(),
            };
            let encoded = hex::encode(output.serialize());
            let amount = output.commitment().amount;
            // An output to a one-time key the wallet already holds an output
            // to: the two share a key image, so the network lets one of
            // them be spent, ever.
            let mut twin = None;
            for (index, held) in wallet.outputs.iter().enumerate() {
                let same_key = match (&held.key_image, &image) {
                    (Some(held), Some(image)) => held == image,
                    _ => {
                        WalletOutput::read(&mut hex::decode(&held.encoded)?.as_slice())
                            .map_err(SendError::invalid)?
                            .key()
                            == output.key()
                    }
                };
                if same_key {
                    twin = Some(index);
                    break;
                }
            }
            let credit = match twin {
                None => {
                    wallet.outputs.push(LocalOutput {
                        encoded,
                        key_image: image,
                        received_height: height,
                        spent: false,
                    });
                    amount
                }
                Some(index) => {
                    let held = &mut wallet.outputs[index];
                    let held_amount =
                        WalletOutput::read(&mut hex::decode(&held.encoded)?.as_slice())
                            .map_err(SendError::invalid)?
                            .commitment()
                            .amount;
                    match spendable_twin(held.spent, held_amount, amount) {
                        Twin::Held => 0,
                        Twin::Found { credit } => {
                            held.encoded = encoded;
                            held.received_height = height;
                            credit
                        }
                    }
                }
            };
            if credit > 0 {
                let entry = transfers
                    .entry(hex::encode(output.transaction()))
                    .or_default();
                entry.0 = entry
                    .0
                    .checked_add(credit)
                    .ok_or_else(|| SendError::Invalid("Monero credit overflow".into()))?;
            }
        }
        for output in &mut wallet.outputs {
            if output
                .key_image
                .as_ref()
                .is_some_and(|image| spent.contains(image))
            {
                output.spent = true;
            }
        }
        for (txid, (credit, debit, fee)) in transfers {
            wallet
                .transfers
                .push(transfer(txid, timestamp, height, credit, debit, fee)?);
        }
        wallet.next_height = height + 1;
        wallet.last_hash = Some(hash);
    }
    Ok(())
}

/// One payment of a Monero send: the address, and the piconeros it gets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
pub(crate) struct MoneroPayment {
    pub address: String,
    pub amount: u64,
}

/// The most payments one transaction makes: Bulletproofs+ prove at most 16
/// outputs, and one is the change.
pub(crate) const MAX_PAYMENTS: usize = 15;

/// The ring size Monero's consensus requires.
const RING: u8 = 16;

/// A ring member's offset as wide as one can be: a varint of 5 bytes,
/// room for 2^35 outputs, which the chain is far from.
const WIDEST_OFFSET: u64 = (1 << 35) - 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PreparedMoneroTransaction {
    pub sender: String,
    /// The account the transaction spends from and returns its change to.
    pub account: u32,
    /// What it pays, in the order reviewed: the recipient, then each
    /// further one.
    pub payments: Vec<MoneroPayment>,
    pub fee: u64,
    pub input_key_images: Vec<String>,
    pub encrypted_plan: String,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
struct PrivatePlan {
    sender: String,
    account: u32,
    payments: Vec<MoneroPayment>,
    fee: u64,
    inputs: Vec<String>,
    encoded: String,
}

/// The daemon's fee priority for `priority`: wallet2's `unimportant`,
/// `normal`, `elevated` and `priority`.
fn daemon_priority(priority: crate::send::FeePriority) -> FeePriority {
    match priority {
        crate::send::FeePriority::Slow => FeePriority::Unimportant,
        crate::send::FeePriority::Normal => FeePriority::Normal,
        crate::send::FeePriority::Fast => FeePriority::Elevated,
        crate::send::FeePriority::Fastest => FeePriority::Priority,
    }
}

/// The account an output belongs to; the primary address's is 0.
fn account_of(output: &WalletOutput) -> u32 {
    output.subaddress().map_or(0, |index| index.account())
}

/// The wallet's unlocked outputs by account, each account's largest first.
pub(crate) fn accounts(
    wallet: &LocalWallet,
) -> Result<std::collections::BTreeMap<u32, Vec<WalletOutput>>, SendError> {
    let mut accounts = std::collections::BTreeMap::<u32, Vec<WalletOutput>>::new();
    for output in wallet.unlocked()? {
        accounts
            .entry(account_of(&output))
            .or_default()
            .push(output);
    }
    for outputs in accounts.values_mut() {
        outputs.sort_by_key(|o| std::cmp::Reverse(o.commitment().amount));
    }
    Ok(accounts)
}

fn sum(outputs: &[WalletOutput]) -> u128 {
    outputs
        .iter()
        .map(|o| u128::from(o.commitment().amount))
        .sum()
}

/// A send's refusal for what monero-wallet refuses to build.
fn refusal(error: monero_wallet::send::SendError) -> SendError {
    use monero_wallet::send::SendError as Build;
    match error {
        Build::NotEnoughFunds { .. } => SendError::insufficient_funds(),
        Build::MultiplePaymentIds => {
            SendError::invalid("A Monero transaction pays at most one integrated address")
        }
        Build::TooManyOutputs => {
            SendError::invalid("A Monero transaction pays at most 15 recipients")
        }
        Build::TooLargeTransaction => {
            SendError::invalid("This Monero transaction would spend too many outputs; send less")
        }
        e => SendError::Internal(e.to_string()),
    }
}

/// The most fee a transaction that spends `inputs` and pays `payments` can
/// need at `fee_rate`: monero-wallet's own fee for it, with every ring
/// member's offset as wide as one can be. A real ring's offsets, which fix
/// the exact fee, are chosen only when the transaction is built.
pub(crate) fn fee_bound(
    fee_rate: FeeRate,
    inputs: &[WalletOutput],
    payments: &[(MoneroAddress, u64)],
    change: Change,
) -> Result<u64, SendError> {
    bound_if_fits(fee_rate, inputs, payments, change)?.ok_or_else(|| {
        SendError::invalid("This Monero transaction would spend too many outputs; send less")
    })
}

/// How many of `outputs`, largest first, one transaction spends at most:
/// every one, or as many as fit under the relay rule's size limit. With
/// them, the fee bound for paying `payments`.
pub(crate) fn most_at_once(
    fee_rate: FeeRate,
    outputs: &[WalletOutput],
    payments: &[(MoneroAddress, u64)],
    change: &Change,
) -> Result<(usize, u64), SendError> {
    let fits = |count: usize| bound_if_fits(fee_rate, &outputs[..count], payments, change.clone());
    if outputs.is_empty() {
        return Ok((0, 0));
    }
    if let Some(bound) = fits(outputs.len())? {
        return Ok((outputs.len(), bound));
    }
    // One input always fits; the size grows with each input added.
    let (mut fitting, mut too_many) = (1, outputs.len());
    while too_many - fitting > 1 {
        let middle = (fitting + too_many) / 2;
        match fits(middle)? {
            Some(_) => fitting = middle,
            None => too_many = middle,
        }
    }
    let bound = fits(fitting)?.ok_or_else(|| SendError::Internal("Monero size bound".into()))?;
    Ok((fitting, bound))
}

/// `fee_bound`, or `None` where `inputs` are more than one transaction can
/// spend.
fn bound_if_fits(
    fee_rate: FeeRate,
    inputs: &[WalletOutput],
    payments: &[(MoneroAddress, u64)],
    change: Change,
) -> Result<Option<u64>, SendError> {
    use monero_wallet::ringct::clsag::Decoys;
    let synthetic = inputs
        .iter()
        .map(|output| {
            let mut bytes = output.key().compress().to_bytes().to_vec();
            output.key_offset().write(&mut bytes)?;
            output.commitment().write(&mut bytes)?;
            let member = [output.key(), output.commitment().commit()];
            Decoys::new(
                vec![WIDEST_OFFSET; usize::from(RING)],
                0,
                vec![member; usize::from(RING)],
            )
            .ok_or_else(|| std::io::Error::other("ring"))?
            .write(&mut bytes)?;
            OutputWithDecoys::read(&mut bytes.as_slice())
        })
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(SendError::invalid)?;
    match SignableTransaction::new(
        RctType::ClsagBulletproofPlus,
        Zeroizing::new([0; 32]),
        synthetic,
        payments.to_vec(),
        change,
        vec![],
        fee_rate,
    ) {
        Ok(plan) => Ok(Some(plan.necessary_fee())),
        Err(monero_wallet::send::SendError::NotEnoughFunds {
            necessary_fee: Some(fee),
            ..
        }) => Ok(Some(fee)),
        Err(monero_wallet::send::SendError::TooLargeTransaction) => Ok(None),
        Err(e) => Err(refusal(e)),
    }
}

/// The most a daemon's fee rate may be, in piconero per unit of weight: the
/// one node the wallet asks sets the fee, so its answer is bounded. A
/// transaction of 2,000 weight pays at most 0.48 XMR under it.
const MAX_FEE_PER_WEIGHT: u64 = 240_000_000;

/// The multiple a fee is rounded up to: 10^4 piconero, the network's own
/// (`PER_KB_FEE_QUANTIZATION_DECIMALS` of 8 against 12 decimals). A larger
/// one rounds every fee up to itself.
const FEE_QUANTIZATION_MASK: u64 = 10_000;

/// The daemon's fee rate for `priority`, refused above
/// [`MAX_FEE_PER_WEIGHT`] or with a rounding coarser than the network's.
pub(crate) async fn fee_rate(
    rpc: &Daemon,
    priority: crate::send::FeePriority,
) -> Result<FeeRate, SendError> {
    let rate = rpc
        .fee_rate(daemon_priority(priority), MAX_FEE_PER_WEIGHT)
        .await
        .map_err(SendError::invalid)?;
    network_rounding(rate)
}

/// `rate`, refused when it rounds a fee coarser than the network does.
fn network_rounding(rate: FeeRate) -> Result<FeeRate, SendError> {
    // `FeeRate` keeps its mask private; its serialization is the rate, then
    // the mask, each eight little-endian bytes.
    let mask = rate.serialize()[8..]
        .try_into()
        .map(u64::from_le_bytes)
        .map_err(|_| SendError::invalid("Monero fee rate is unreadable"))?;
    if mask > FEE_QUANTIZATION_MASK {
        return Err(SendError::invalid(
            "The Monero node rounds fees coarser than the network does",
        ));
    }
    Ok(rate)
}

/// Build the transaction that makes `payments`, from one account: the one
/// with the most unlocked funds, its largest outputs first, its change to
/// that account's address 0. A send that spends as many of them as one
/// transaction can and would get back no more than the fee bound
/// over-reserved pays that remainder to its first recipient instead: the
/// most a preview offers (`most_at_once`) is quoted with the bound.
pub(crate) async fn prepare(
    wallet: &LocalWallet,
    rpc: &Daemon,
    pair: ViewPair,
    payments: &[MoneroPayment],
    priority: crate::send::FeePriority,
    encryption_key: &[u8],
) -> Result<PreparedMoneroTransaction, SendError> {
    let network = crate::derivation::monero::address_network(wallet.chain_id)?;
    if payments.is_empty() || payments.iter().any(|p| p.amount == 0) {
        return Err(SendError::invalid("amount must be positive"));
    }
    if payments.len() > MAX_PAYMENTS {
        return Err(SendError::invalid(
            "A Monero transaction pays at most 15 recipients",
        ));
    }
    let mut addressed = payments
        .iter()
        .map(|payment| {
            MoneroAddress::from_str(network, &payment.address)
                .map(|address| (address, payment.amount))
                .map_err(SendError::invalid)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if wallet.next_height < wallet.target_height {
        return Err(SendError::Invalid(
            "Monero local wallet must finish syncing before building".into(),
        ));
    }
    let fee_rate = fee_rate(rpc, priority).await?;
    let all = accounts(wallet)?;
    let held: u128 = all.values().map(|outputs| sum(outputs)).sum();
    let Some((account, candidates)) = all
        .into_iter()
        .max_by_key(|(account, outputs)| (sum(outputs), std::cmp::Reverse(*account)))
    else {
        return Err(SendError::InsufficientFunds(
            "Insufficient unlocked Monero funds".into(),
        ));
    };
    let change = || Change::new(pair.clone(), SubaddressIndex::new(account, 0));
    let outgoing = Zeroizing::new(rand::random::<[u8; 32]>());
    let mut rng = rand::rngs::OsRng;
    let mut inputs = Vec::new();
    let mut spent = Vec::new();
    let mut images = Vec::new();
    let mut plan = None;
    for output in &candidates {
        let image = wallet
            .outputs
            .iter()
            .find(|o| o.encoded == hex::encode(output.serialize()))
            .ok_or_else(|| SendError::Invalid("Missing Monero output".into()))?
            .key_image
            .clone()
            .ok_or_else(|| SendError::invalid("A view-only Monero wallet cannot spend."))?;
        inputs.push(
            OutputWithDecoys::new(
                &mut rng,
                rpc,
                RING,
                (wallet.next_height - 1) as usize,
                output.clone(),
            )
            .await
            .map_err(SendError::invalid)?,
        );
        spent.push(output.clone());
        images.push(image);
        match SignableTransaction::new(
            RctType::ClsagBulletproofPlus,
            outgoing.clone(),
            inputs.clone(),
            addressed.clone(),
            change(),
            vec![],
            fee_rate,
        ) {
            Ok(built) => {
                plan = Some(built);
                break;
            }
            Err(monero_wallet::send::SendError::NotEnoughFunds { .. }) => continue,
            Err(e) => return Err(refusal(e)),
        }
    }
    let Some(mut plan) = plan else {
        return Err(SendError::InsufficientFunds(if held > sum(&candidates) {
            "No single Monero account holds enough unlocked funds; a send spends from one account"
                .into()
        } else {
            "Insufficient unlocked Monero funds".into()
        }));
    };
    let fee = plan.necessary_fee();
    // The outputs spent, largest first, are as many as one transaction
    // spends when none is left or the next would not fit.
    let most = spent.len() == candidates.len()
        || bound_if_fits(fee_rate, &candidates[..=spent.len()], &addressed, change())?.is_none();
    if most {
        let paid: u128 = addressed
            .iter()
            .map(|(_, amount)| u128::from(*amount))
            .sum();
        let remainder = sum(&spent) - paid - u128::from(fee);
        let slack = fee_bound(fee_rate, &spent, &addressed, change())?.saturating_sub(fee);
        if remainder > 0 && remainder <= u128::from(slack) {
            let first = &mut addressed[0].1;
            *first = first
                .checked_add(u64::try_from(remainder).map_err(SendError::invalid)?)
                .ok_or_else(|| SendError::invalid("Monero amount overflow"))?;
            plan = SignableTransaction::new(
                RctType::ClsagBulletproofPlus,
                outgoing.clone(),
                inputs,
                addressed.clone(),
                change(),
                vec![],
                fee_rate,
            )
            .map_err(refusal)?;
            if plan.necessary_fee() != fee {
                return Err(SendError::Internal(
                    "Monero fee changed when sending the whole account".into(),
                ));
            }
        }
    }
    let payments: Vec<MoneroPayment> = payments
        .iter()
        .zip(&addressed)
        .map(|(payment, (_, amount))| MoneroPayment {
            address: payment.address.clone(),
            amount: *amount,
        })
        .collect();
    let private = PrivatePlan {
        sender: wallet.sender.clone(),
        account,
        payments: payments.clone(),
        fee,
        inputs: images.clone(),
        encoded: hex::encode(plan.serialize()),
    };
    let json = Zeroizing::new(serde_json::to_vec(&private)?);
    let encrypted = crate::secrets::seed_envelope::encrypt(&json, encryption_key)?;
    Ok(PreparedMoneroTransaction {
        sender: wallet.sender.clone(),
        account,
        payments,
        fee,
        input_key_images: images,
        encrypted_plan: String::from_utf8(encrypted).map_err(SendError::invalid)?,
    })
}

impl PreparedMoneroTransaction {
    /// The transaction key `r` the plan's transaction is built with, and
    /// the `count` keys after it, which a transaction that carries
    /// additional keys uses for its outputs in turn: what monero-wallet's
    /// `TransactionKeys` derives from the plan's outgoing view key and
    /// inputs.
    pub(crate) fn transaction_keys(
        &self,
        encryption_key: &[u8],
        count: usize,
    ) -> Result<(Zeroizing<[u8; 32]>, Vec<Zeroizing<[u8; 32]>>), SendError> {
        use std::io::Read;
        let json = Zeroizing::new(crate::secrets::seed_envelope::decrypt(
            self.encrypted_plan.as_bytes(),
            encryption_key,
        )?);
        let plan: PrivatePlan = serde_json::from_str(&json)?;
        let raw = Zeroizing::new(hex::decode(&plan.encoded)?);
        // SignableTransaction::write: the RingCT type, the outgoing view
        // key, then the inputs.
        let mut reader = raw
            .get(1..)
            .ok_or_else(|| SendError::invalid("Empty Monero plan"))?;
        let mut outgoing = Zeroizing::new([0u8; 32]);
        reader
            .read_exact(outgoing.as_mut())
            .map_err(SendError::invalid)?;
        let inputs = monero_wallet::io::read_vec(OutputWithDecoys::read, None, &mut reader)
            .map_err(SendError::invalid)?;
        let mut keys = monero_wallet::send::TransactionKeys::new(
            &outgoing,
            inputs
                .iter()
                .map(|input| (input.key(), input.commitment().commit()))
                .collect(),
        )
        .map(|key| Zeroizing::new((*key).into().to_bytes()));
        let main = keys
            .next()
            .ok_or_else(|| SendError::Internal("no Monero transaction key".into()))?;
        Ok((main, keys.take(count).collect()))
    }

    pub(crate) fn sign(
        &self,
        private: &str,
        encryption_key: &[u8],
        wallet: &LocalWallet,
    ) -> Result<(String, String), SendError> {
        let json = Zeroizing::new(crate::secrets::seed_envelope::decrypt(
            self.encrypted_plan.as_bytes(),
            encryption_key,
        )?);
        let plan: PrivatePlan = serde_json::from_str(&json)?;
        if plan.sender != self.sender
            || plan.account != self.account
            || plan.payments != self.payments
            || plan.fee != self.fee
            || plan.inputs != self.input_key_images
        {
            return Err(SendError::Invalid("Monero reviewed content changed".into()));
        }
        if wallet.sender != self.sender {
            return Err(SendError::Invalid("Monero sender mismatch".into()));
        }
        let unlocked = wallet.unlocked()?;
        for image in &self.input_key_images {
            if !wallet.outputs.iter().any(|o| {
                o.key_image.as_ref() == Some(image)
                    && !o.spent
                    && unlocked
                        .iter()
                        .any(|u| hex::encode(u.serialize()) == o.encoded)
            }) {
                return Err(SendError::Invalid(
                    "Monero input spent or unavailable; sync and rebuild".into(),
                ));
            }
        }
        let raw = Zeroizing::new(hex::decode(&plan.encoded)?);
        let mut reader = raw.as_slice();
        let plan = SignableTransaction::read(&mut reader).map_err(SendError::invalid)?;
        if !reader.is_empty() {
            return Err(SendError::Invalid("Trailing data in Monero plan".into()));
        }
        let (spend, _) = keys(private)?;
        let transaction = plan
            .sign(&mut rand::rngs::OsRng, &spend)
            .map_err(SendError::invalid)?;
        Ok((
            hex::encode(transaction.serialize()),
            hex::encode(transaction.hash()),
        ))
    }
}

#[cfg(test)]
mod twin_output_tests {
    use super::*;

    /// A second output to a key the wallet holds one to is counted once:
    /// the larger of the two while neither is spent, never both, and
    /// nothing once the held one is spent.
    #[test]
    fn of_two_outputs_to_one_key_the_larger_unspent_one_counts() {
        assert_eq!(spendable_twin(false, 5, 5), Twin::Held);
        assert_eq!(spendable_twin(false, 5, 3), Twin::Held);
        assert_eq!(spendable_twin(false, 5, 9), Twin::Found { credit: 4 });
        assert_eq!(spendable_twin(true, 5, 9), Twin::Held);
        assert_eq!(spendable_twin(true, 5, 1), Twin::Held);
    }
}

#[cfg(test)]
mod fee_rate_tests {
    use super::*;

    /// A daemon's rounding mask above the network's is refused: every fee
    /// is rounded up to a multiple of it, so a mask of one XMR makes each
    /// transaction pay at least one XMR whatever the rate says.
    #[test]
    fn a_mask_coarser_than_the_networks_is_refused() {
        let rate = |mask| FeeRate::new(20_000, mask).unwrap();
        assert_eq!(
            network_rounding(rate(FEE_QUANTIZATION_MASK)).unwrap(),
            rate(FEE_QUANTIZATION_MASK)
        );
        assert!(network_rounding(rate(1)).is_ok());
        for mask in [FEE_QUANTIZATION_MASK + 1, 1_000_000_000_000, u64::MAX] {
            assert!(network_rounding(rate(mask)).is_err(), "{mask}");
        }
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;

    fn wallet(used: &[(u32, u32)]) -> LocalWallet {
        LocalWallet {
            wallet_id: "w".into(),
            chain_id: crate::registry::Chain::Monero,
            sender: String::new(),
            restore_height: 0,
            next_height: 0,
            timestamps: Vec::new(),
            last_hash: None,
            target_height: 0,
            outputs: Vec::new(),
            transfers: Vec::new(),
            used_subaddresses: used.iter().copied().collect(),
            pool: Vec::new(),
            pool_spent: Vec::new(),
            imported_key_images: Default::default(),
        }
    }

    /// wallet2's 50:200 from nothing; past each account's highest used and
    /// the highest account used; and in account 0 past what was handed out.
    #[test]
    fn the_window_is_wallet2s_lookahead_past_what_was_used() {
        let fresh = wallet(&[]).window(0);
        assert_eq!(fresh.len(), 50);
        assert!(fresh.values().all(|bound| *bound == 200));
        let used = wallet(&[(0, 300), (49, 199)]).window(0);
        assert_eq!(used.len(), 100);
        assert_eq!(
            (used[&0], used[&1], used[&49], used[&99]),
            (501, 200, 400, 200)
        );
        assert_eq!(wallet(&[(0, 300)]).window(700)[&0], 900);
        assert_eq!(wallet(&[(0, 0)]).window(0)[&0], 201);
    }
}
