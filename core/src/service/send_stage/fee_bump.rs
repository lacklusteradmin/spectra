//! Speeding up and cancelling pending Bitcoin transactions. A replacement
//! (BIP-125) of the wallet's own send spends all of its inputs again at a
//! higher fee; a child spends an unconfirmed output paying the wallet back
//! to it, at a fee that lifts its parent with it. Each is a staged send:
//! reviewed, signed and broadcast like any other.

use super::utxo::{FeePolicy, change_dust, select};
use super::*;
use crate::api::utxo::{Txid, UtxoInput};
use crate::send::account_utxo::{AccountProtocol, PreparedAccountTransfer};
use crate::send::stages::{
    NewArtifact, PreparedPayload, SendArtifactReview, SendStage, StoredSend, UtxoPreparedInput,
    WalletOperation,
};
use crate::store::persistence_models::TransactionFailure;
use crate::store::wallet_domain::TransactionStatus;
use std::collections::{BTreeMap, BTreeSet};

/// Bitcoin Core's incremental relay fee before version 29.1, in sat/vB: a
/// replacement pays at least the fees it evicts and this much again for
/// each of its own virtual bytes. Version 29.1 lowered its default to 0.1;
/// the older floor relays on both.
const INCREMENTAL_RELAY_FEE: u64 = 1;

/// The most transactions one replacement evicts, the replaced one and its
/// unconfirmed descendants together: Bitcoin Core's
/// `MAX_REPLACEMENT_CANDIDATES` (BIP-125 rule 5) through version 30.
/// Version 31 counts the clusters a replacement conflicts with instead,
/// which for one replaced transaction is one.
const MAX_REPLACEMENT_CANDIDATES: usize = 100;

/// What a replacement evicts: the replaced transaction first, then every
/// unconfirmed transaction spending it, directly or through another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Evicted(Vec<EvictedTransaction>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct EvictedTransaction {
    fee: u64,
    weight: u64,
    /// The positions of the evicted transactions whose outputs it spends.
    spends: Vec<usize>,
}

impl Evicted {
    /// The replaced transaction alone, paying `fee` over `weight` units.
    pub(super) fn alone(fee: u64, weight: u64) -> Self {
        Self(vec![EvictedTransaction {
            fee,
            weight,
            spends: Vec::new(),
        }])
    }

    /// With one more, paying `fee` over `weight` units and spending outputs
    /// of those at `spends`: 0 is the replaced transaction, and each one
    /// added takes the next position.
    pub(super) fn with(mut self, fee: u64, weight: u64, spends: &[usize]) -> Self {
        self.0.push(EvictedTransaction {
            fee,
            weight,
            spends: spends.to_vec(),
        });
        self
    }

    /// Every evicted fee together.
    fn fee(&self) -> u128 {
        self.0.iter().map(|tx| u128::from(tx.fee)).sum()
    }

    /// The fee and weight of the evicted set paying the most per weight unit
    /// among those holding, with each member, every evicted transaction it
    /// spends: in any prefix of any order of the cluster around them, the
    /// evicted transactions pay at most this rate. Dinkelbach's iteration
    /// from the whole set: each step finds the set gaining most over the
    /// rate found so far, a maximum-weight closure ([`max_closure`]), until
    /// none gains.
    fn best_chunk(&self) -> (u128, u128) {
        let total = |set: &[bool]| {
            self.0
                .iter()
                .zip(set)
                .filter(|(_, held)| **held)
                .fold((0u128, 0u128), |(fee, weight), (tx, _)| {
                    (fee + u128::from(tx.fee), weight + u128::from(tx.weight))
                })
        };
        let mut best = total(&vec![true; self.0.len()]);
        loop {
            let (fee, weight) = (best.0 as i128, best.1 as i128);
            let gains: Vec<i128> = self
                .0
                .iter()
                .map(|tx| i128::from(tx.fee) * weight - i128::from(tx.weight) * fee)
                .collect();
            let spends: Vec<&[usize]> = self.0.iter().map(|tx| tx.spends.as_slice()).collect();
            let found = total(&max_closure(&gains, &spends));
            if found.0 * best.1 <= best.0 * found.1 {
                return best;
            }
            best = found;
        }
    }
}

/// The positions of `gains` whose total gain is greatest among the sets
/// holding, with each position, every one its `spends` names: the source
/// side of a minimum cut (Picard), each gain an edge from the source or to
/// the sink and each spend an edge no cut crosses, by shortest augmenting
/// paths (Edmonds–Karp) over at most as many positions as a replacement
/// evicts.
fn max_closure(gains: &[i128], spends: &[&[usize]]) -> Vec<bool> {
    let count = gains.len();
    let (source, sink) = (count, count + 1);
    let mut capacity = vec![vec![0i128; count + 2]; count + 2];
    for (position, gain) in gains.iter().enumerate() {
        if *gain > 0 {
            capacity[source][position] = *gain;
        } else {
            capacity[position][sink] = -gain;
        }
        for spent in spends[position].iter().filter(|spent| **spent < count) {
            capacity[position][*spent] = i128::MAX / 2;
        }
    }
    loop {
        let mut previous = vec![usize::MAX; count + 2];
        previous[source] = source;
        let mut queue = std::collections::VecDeque::from([source]);
        while let Some(node) = queue.pop_front() {
            for next in 0..count + 2 {
                if previous[next] == usize::MAX && capacity[node][next] > 0 {
                    previous[next] = node;
                    queue.push_back(next);
                }
            }
        }
        if previous[sink] == usize::MAX {
            return previous[..count]
                .iter()
                .map(|from| *from != usize::MAX)
                .collect();
        }
        let mut flow = i128::MAX;
        let mut node = sink;
        while node != source {
            flow = flow.min(capacity[previous[node]][node]);
            node = previous[node];
        }
        node = sink;
        while node != source {
            capacity[previous[node]][node] -= flow;
            capacity[node][previous[node]] += flow;
            node = previous[node];
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// Build a replacement of the wallet's own pending Bitcoin send whose
    /// history record is `transaction_id`, at `fee_rate` sat/vB: a speed-up
    /// pays the same recipients, adding the wallet's confirmed coins if its
    /// change cannot pay the fee; a cancel returns everything it spent to
    /// the wallet. A cancel can only be cancelled again.
    pub async fn build_bitcoin_replacement(
        &self,
        transaction_id: String,
        fee_rate: String,
        cancel: bool,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            this.bitcoin_replacement(&transaction_id, &fee_rate, cancel)
                .await
        })
        .await
    }

    /// Build a child of the pending transaction `txid` that spends its
    /// output `vout`, which pays the wallet `wallet_id`, back to the wallet,
    /// adding the wallet's confirmed coins if that output cannot pay the
    /// fee: enough fee that the two pay `fee_rate` sat/vB together.
    pub async fn build_bitcoin_child_pays_for_parent(
        &self,
        wallet_id: String,
        txid: String,
        vout: u32,
        fee_rate: String,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            this.bitcoin_child_pays_for_parent(&wallet_id, &txid, vout, &fee_rate)
                .await
        })
        .await
    }
}

/// The sat/vB rate `fee` pays over `vsize`, to one decimal place, rounded
/// down.
fn rate_of(fee: u64, vsize: u64) -> String {
    let tenths = u128::from(fee) * 10 / u128::from(vsize.max(1));
    crate::amount::decimal::from_units(tenths, 1)
}

/// The least fee a replacement of `vsize` pays for what it evicts for
/// Bitcoin Core 29, 30 and 31 to relay it (`MemPoolAccept::ReplacementChecks`
/// and `policy/rbf.cpp`):
///
/// - every evicted fee, the descendants' included, and the incremental
///   relay fee over its own size (BIP-125 rules 3 and 4, on all three);
/// - a higher rate than the replaced transaction's own, in whole sat per
///   1,000 vB, as 29 rounds both rates down and 30 compares them exactly
///   (rule 6, which 31 no longer has);
/// - the rate of the best chunk of what it evicts ([`Evicted::best_chunk`])
///   per weight unit over four units a virtual byte, for 31, which relays
///   a replacement only where the feerate diagram of the clusters after it
///   is better than that of the clusters it changes: nowhere lower and
///   somewhere higher (`ImprovesFeerateDiagram`, `CompareChunks`), each
///   chunk weighed by its weight.
///
/// Why that rate and those fees are enough for 31. Let C be the cluster of
/// the replaced transaction, E what the replacement R evicts, A the rest of
/// C, and L the node's order of C, whose chunks are the diagram before: the
/// upper hull of the points (weight, fee) of L's prefixes. R spends the
/// replaced transaction's inputs, confirmed when that was built, and
/// confirmed coins (`account_inputs`), so R is a cluster of its own. The
/// node keeps L's order of what remains of A when it splits it, and its
/// relinearization never returns a worse order (`Linearize`,
/// `PostLinearize`), so the diagram after is at least the merge of R's
/// chunk with the chunks of L's order of A. A prefix P of L splits into
/// P ∩ A, a prefix of that order, and P ∩ E, which holds every evicted
/// transaction its members spend: its rate is at most the best chunk's, so
/// at most R's, and its fee at most E's, so below R's. R's chunk, or as
/// much of it as P ∩ E weighs, beside L's order of A up to P ∩ A therefore
/// reaches fee(P) at P's weight: the diagram after is nowhere below the one
/// before, and above it at its end. Where R has unconfirmed parents, after
/// a reorganization, the same holds as long as the node orders R's cluster
/// optimally, as it does each cluster it finishes within its cost budget:
/// P ∩ A in L's order, then R, then the rest of A, is one order of it.
/// Where E is the whole cluster and the node's order of it is optimal, its
/// first chunk is the best chunk, so the rate is also needed. Nodes weigh a
/// transaction by its weight, or its sigop cost times 20 where that is more
/// (`GetSigOpsAdjustedWeight`), which the scripts signed here do not reach:
/// R's rate is taken over four times its estimated virtual size, at least
/// its weight, and the evicted transactions' over their own weights, at
/// most what nodes weigh them by.
pub(super) fn replacement_minimum_fee(evicted: &Evicted, vsize: u64) -> u64 {
    let vsize = u128::from(vsize);
    let relay = evicted.fee() + vsize * u128::from(INCREMENTAL_RELAY_FEE);
    let replaced = &evicted.0[0];
    let per_kvb = u128::from(replaced.fee) * 1_000 / u128::from(replaced.weight.div_ceil(4).max(1));
    let higher_rate = ((per_kvb + 1) * vsize).div_ceil(1_000);
    let (chunk_fee, chunk_weight) = evicted.best_chunk();
    let diagram = (chunk_fee * 4 * vsize).div_ceil(chunk_weight.max(1));
    u64::try_from(relay.max(higher_rate).max(diagram)).unwrap_or(u64::MAX)
}

/// The virtual size of a Bitcoin account transfer once signed, at most.
fn estimated_vsize(prepared: &PreparedAccountTransfer) -> Result<u64, SpectraBridgeError> {
    Ok(crate::send::bitcoin::estimate_vsize(
        prepared
            .inputs
            .iter()
            .map(|input| input.utxo.script_pubkey.as_slice()),
        prepared.outputs.iter().map(|(script, _)| script.len()),
    )?)
}

/// The sends among `spends` (each a transaction and the transactions its
/// inputs spend outputs of) that spend an output of one in `from`, or of
/// another send so found: by index.
pub(super) fn spending(spends: &[(Txid, BTreeSet<Txid>)], from: BTreeSet<Txid>) -> Vec<usize> {
    let mut evicted = from;
    let mut found = Vec::new();
    loop {
        let before = found.len();
        for (index, (txid, parents)) in spends.iter().enumerate() {
            if !found.contains(&index) && !evicted.contains(txid) && !parents.is_disjoint(&evicted)
            {
                evicted.insert(*txid);
                found.push(index);
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

impl WalletService {
    async fn bitcoin_replacement(
        &self,
        transaction_id: &str,
        fee_rate: &str,
        cancel: bool,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let refused = || {
            SpectraBridgeError::invalid("Only a pending Bitcoin send can be sped up or cancelled")
        };
        let original = self.load_send_artifact(transaction_id.to_string()).await?;
        let chain = original.view.chain_id;
        let PreparedPayload::AccountTransfer(replaced) = &original.prepared else {
            return Err(refused());
        };
        let cancelled = match &original.view.operation {
            None => false,
            Some(WalletOperation::ReplaceTransaction { cancel, .. }) => *cancel,
            Some(_) => return Err(refused()),
        };
        let hash = original.view.transaction_hash.clone().ok_or_else(refused)?;
        if !chain.takes_utxo_send_options()
            || original.view.asset != chain.coin_symbol()
            || replaced.protocol != AccountProtocol::Bitcoin
            || original.view.stage != SendStage::Signed
            || original.view.staking.is_some()
            || self
                .history_record(transaction_id)
                .await?
                .is_none_or(|record| record.status != TransactionStatus::Pending)
        {
            return Err(refused());
        }
        if cancelled && !cancel {
            return Err(SpectraBridgeError::invalid(
                "A cancelled send can only be cancelled again",
            ));
        }
        if self
            .fetch_utxo_tx_status(chain, hash.clone())
            .await?
            .confirmed
        {
            return Err(SpectraBridgeError::failure(
                "The transaction is confirmed; there is nothing to replace",
            ));
        }
        let policy = self.account_fee_policy(chain, Some(fee_rate)).await?;
        let evicted = self.evicted_by_replacing(&original).await?;
        let sender = original.view.sender.clone();
        let change_script = crate::send::account_utxo::source_script(chain, &sender)?;
        let mut request = original.request.clone();
        let (payments, candidates) = if cancel {
            (Vec::new(), Vec::new())
        } else {
            let count = 1
                + original.view.additional_payments.len()
                + usize::from(original.view.memo.is_some());
            let spent: BTreeSet<_> = replaced
                .inputs
                .iter()
                .map(|input| (input.utxo.txid, input.utxo.vout))
                .collect();
            let mut candidates = self.account_inputs(chain, &original.view.wallet_id).await?;
            candidates.retain(|input| !spent.contains(&(input.utxo.txid, input.utxo.vout)));
            (
                replaced.outputs.get(..count).ok_or_else(refused)?.to_vec(),
                candidates,
            )
        };
        let selection = select(
            replaced.inputs.clone(),
            candidates,
            &payments,
            &policy,
            &change_script,
            change_dust(chain)?,
            None,
        )?;
        let mut outputs = payments;
        if selection.change > 0 {
            outputs.push((change_script, selection.change));
        }
        // A speed-up pays the same silent payments, whose keys its own
        // inputs derive at signing.
        let silent_payments = if cancel {
            Vec::new()
        } else {
            replaced.silent_payments.clone()
        };
        let prepared = PreparedAccountTransfer {
            inputs: selection.inputs,
            outputs,
            fee: selection.fee,
            protocol: AccountProtocol::Bitcoin,
            silent_payments,
        };
        prepared.validate()?;
        let vsize = estimated_vsize(&prepared)?;
        let minimum = replacement_minimum_fee(&evicted, vsize);
        if prepared.fee < minimum {
            return Err(SpectraBridgeError::refused(
                "A replacement must pay at least %@ sat/vB.",
                [minimum.div_ceil(vsize).to_string()],
            ));
        }
        let units = |sats: u64| crate::amount::decimal::from_units(u128::from(sats), 8);
        request.fee_rate_svb = crate::amount::decimal::canonical(fee_rate);
        request.fee_sat = None;
        request.coins = Vec::new();
        if cancel {
            request.to_address = sender.clone();
            request.amount_str = units(selection.change);
            request.memo = None;
            request.additional_payments = Vec::new();
        }
        let paid: u64 = prepared.outputs
            [..prepared.outputs.len() - usize::from(selection.change > 0)]
            .iter()
            .map(|(_, value)| value)
            .sum();
        self.save_prepared_send(NewArtifact {
            sender,
            asset: original.view.asset.clone(),
            symbol: original.view.symbol.clone(),
            staking: None,
            operation: Some(WalletOperation::ReplaceTransaction {
                replaced: hash.to_ascii_lowercase(),
                cancel,
            }),
            review: SendArtifactReview {
                total: Some(units(paid + prepared.fee)),
                ..SendArtifactReview::default()
            },
            signing_payload_hex: String::new(),
            request,
            prepared: PreparedPayload::AccountTransfer(prepared),
        })
        .await
    }

    async fn bitcoin_child_pays_for_parent(
        &self,
        wallet_id: &str,
        txid: &str,
        vout: u32,
        fee_rate: &str,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let wallet = self.stored_wallet(wallet_id).await?;
        let chain = wallet.chain_id;
        if !chain.takes_utxo_send_options() || wallet.multisig_policy.is_some() {
            return Err(SpectraBridgeError::invalid(
                "Only a Bitcoin wallet's own account can speed up a transaction",
            ));
        }
        let txid: Txid = txid
            .trim()
            .parse()
            .map_err(|_| SpectraBridgeError::invalid("Invalid txid"))?;
        if self
            .frozen_outpoints(wallet_id, chain)
            .await?
            .contains(&(txid.to_string(), vout))
        {
            return Err(SpectraBridgeError::invalid(
                "The coin is frozen; thaw it to spend it",
            ));
        }
        let client = self.utxo_client(chain, &[EndpointCapability::Utxo]).await?;
        let parent = client.fetch_verified_transaction(txid).await?;
        let output = usize::try_from(vout)
            .ok()
            .and_then(|index| parent.output.get(index))
            .ok_or_else(|| SpectraBridgeError::invalid("The transaction has no such output"))?;
        let source = self
            .account_utxo_send_sources(wallet_id, chain)
            .await?
            .into_iter()
            .find(|source| source.script_pubkey == output.script_pubkey.as_bytes())
            .ok_or_else(|| SpectraBridgeError::invalid("The output does not pay this wallet"))?;
        self.pending_plain_output(chain, &source.address, txid, vout)
            .await?;
        // The parent's fee from what each input spends, read from its own
        // transaction; each confirmed, so parent and child are the whole
        // package that a miner weighs.
        let mut spent = 0u64;
        for input in &parent.input {
            let previous = &input.previous_output;
            if !self
                .fetch_utxo_tx_status(chain, previous.txid.to_string())
                .await?
                .confirmed
            {
                return Err(SpectraBridgeError::invalid(
                    "The transaction spends another unconfirmed one; speed that one up first",
                ));
            }
            let funding = client
                .fetch_verified_transaction(previous.txid.into())
                .await?;
            let value = usize::try_from(previous.vout)
                .ok()
                .and_then(|index| funding.output.get(index))
                .ok_or_else(|| SpectraBridgeError::failure("The transaction spends no output"))?
                .value
                .to_sat();
            spent = spent
                .checked_add(value)
                .ok_or_else(|| SpectraBridgeError::failure("input total overflow"))?;
        }
        let parent_fee = parent
            .output
            .iter()
            .try_fold(0u64, |sum, output| sum.checked_add(output.value.to_sat()))
            .and_then(|paid| spent.checked_sub(paid))
            .ok_or_else(|| {
                SpectraBridgeError::failure("The transaction pays more than it spends")
            })?;
        let parent_vsize = parent.vsize() as u64;
        let FeePolicy::Rate(rate) = self.account_fee_policy(chain, Some(fee_rate)).await? else {
            return Err(SpectraBridgeError::invalid("Invalid fee rate"));
        };
        if super::litecoin::fee_for_vsize(&rate, parent_vsize)? <= parent_fee {
            return Err(SpectraBridgeError::invalid(
                "The transaction already pays this fee rate",
            ));
        }
        let policy = FeePolicy::Package {
            rate: rate.clone(),
            parent_vsize,
            parent_fee,
            floor: chain.min_fee_rate().unwrap_or(1),
        };
        let forced = vec![UtxoPreparedInput {
            utxo: UtxoInput {
                txid,
                vout,
                value: output.value.to_sat(),
                script_pubkey: source.script_pubkey.clone(),
            },
            source: source.clone(),
        }];
        let sender = wallet
            .address_on(chain)
            .ok_or_else(|| SpectraBridgeError::failure("Wallet has no address on this network"))?
            .to_string();
        let change_script = crate::send::account_utxo::source_script(chain, &sender)?;
        let candidates = self.account_inputs(chain, wallet_id).await?;
        let selection = select(
            forced,
            candidates,
            &[],
            &policy,
            &change_script,
            change_dust(chain)?,
            None,
        )?;
        let prepared = PreparedAccountTransfer {
            inputs: selection.inputs,
            outputs: vec![(change_script, selection.change)],
            fee: selection.fee,
            protocol: AccountProtocol::Bitcoin,
            silent_payments: Vec::new(),
        };
        prepared.validate()?;
        let vsize = crate::send::bitcoin::estimate_vsize(
            prepared
                .inputs
                .iter()
                .map(|input| input.utxo.script_pubkey.as_slice()),
            [prepared.outputs[0].0.len()],
        )?;
        let units = |sats: u64| crate::amount::decimal::from_units(u128::from(sats), 8);
        let request = crate::send::SendExecutionRequest {
            chain_id: chain,
            wallet_id: wallet_id.to_string(),
            password: None,
            to_address: sender.clone(),
            amount_str: units(selection.change),
            contract_address: None,
            token_standard: None,
            token_decimals: None,
            fee_rate_svb: Some(rate),
            fee_sat: None,
            gas_budget: None,
            fee_amount: None,
            evm_overrides: None,
            memo: None,
            coins: Vec::new(),
            additional_payments: Vec::new(),
            fee_priority: None,
        };
        let symbol = super::send_records::send_asset_names(&self.app_state().await, chain, None).0;
        self.save_prepared_send(NewArtifact {
            sender,
            asset: chain.coin_symbol().into(),
            symbol,
            staking: None,
            operation: Some(WalletOperation::ChildPaysForParent {
                parent: txid.to_string(),
                vout,
                package_fee_rate: rate_of(parent_fee + prepared.fee, parent_vsize + vsize),
            }),
            review: SendArtifactReview {
                total: Some(units(prepared.fee)),
                ..SendArtifactReview::default()
            },
            signing_payload_hex: String::new(),
            request,
            prepared: PreparedPayload::AccountTransfer(prepared),
        })
        .await
    }

    /// An unconfirmed output at `address` that its indexer still lists as
    /// unspent and its Ordinals indexer as carrying nothing else.
    async fn pending_plain_output(
        &self,
        chain: Chain,
        address: &str,
        txid: Txid,
        vout: u32,
    ) -> Result<(), SpectraBridgeError> {
        let listed = self
            .utxo_client(chain, &[EndpointCapability::Utxo])
            .await?
            .fetch_utxos(address)
            .await?
            .into_iter()
            .find(|utxo| utxo.txid.parse::<Txid>().ok() == Some(txid) && utxo.vout == vout)
            .ok_or_else(|| SpectraBridgeError::failure("The output is spent or not listed"))?;
        if listed.status.confirmed {
            return Err(SpectraBridgeError::invalid(
                "The transaction is confirmed already",
            ));
        }
        if !self
            .ordinals_client(chain)
            .await?
            .fetch_plain_outpoints(address)
            .await?
            .items
            .contains(&(txid, vout))
        {
            return Err(SpectraBridgeError::invalid(
                "The output carries an inscription or a rune, or the Ordinals indexer does not list it",
            ));
        }
        Ok(())
    }

    /// Before a replacement or a child is signed: the inputs the chain has
    /// not confirmed are still spendable by it. A replacement's are the
    /// replaced transaction's inputs, while it is still unconfirmed (its fee
    /// against what it evicts is read again before, by
    /// [`Self::validate_replacement_state`]); a child's is its parent's
    /// output, still unconfirmed, unspent and plain. Every other input is
    /// confirmed and checked as any send's.
    pub(super) async fn pending_inputs(
        &self,
        stored: &StoredSend,
    ) -> Result<BTreeSet<(Txid, u32)>, SpectraBridgeError> {
        let chain = stored.view.chain_id;
        let PreparedPayload::AccountTransfer(prepared) = &stored.prepared else {
            return Ok(BTreeSet::new());
        };
        match &stored.view.operation {
            Some(WalletOperation::ReplaceTransaction { replaced, .. }) => {
                let txid: Txid = replaced
                    .parse()
                    .map_err(|_| SpectraBridgeError::invalid("Invalid txid"))?;
                if self
                    .fetch_utxo_tx_status(chain, replaced.clone())
                    .await?
                    .confirmed
                {
                    return Err(SpectraBridgeError::failure(
                        "The transaction is confirmed; there is nothing to replace",
                    ));
                }
                let spent: BTreeSet<(Txid, u32)> = self
                    .utxo_client(chain, &[EndpointCapability::Utxo])
                    .await?
                    .fetch_verified_transaction(txid)
                    .await?
                    .input
                    .iter()
                    .map(|input| {
                        (
                            input.previous_output.txid.into(),
                            input.previous_output.vout,
                        )
                    })
                    .collect();
                let ours: BTreeSet<(Txid, u32)> = prepared
                    .inputs
                    .iter()
                    .map(|input| (input.utxo.txid, input.utxo.vout))
                    .collect();
                if !spent.is_subset(&ours) {
                    return Err(SpectraBridgeError::failure(
                        "The replacement no longer spends every input of the transaction; build and review again",
                    ));
                }
                Ok(spent)
            }
            Some(WalletOperation::ChildPaysForParent { parent, vout, .. }) => {
                let input = &prepared.inputs[0];
                self.pending_plain_output(chain, &input.source.address, input.utxo.txid, *vout)
                    .await?;
                let txid: Txid = parent
                    .parse()
                    .map_err(|_| SpectraBridgeError::invalid("Invalid txid"))?;
                let output = self
                    .utxo_client(chain, &[EndpointCapability::Utxo])
                    .await?
                    .fetch_verified_transaction(txid)
                    .await?
                    .output
                    .get(*vout as usize)
                    .cloned()
                    .ok_or_else(|| {
                        SpectraBridgeError::failure("The transaction has no such output")
                    })?;
                if output.value.to_sat() != input.utxo.value
                    || output.script_pubkey.as_bytes() != input.utxo.script_pubkey
                {
                    return Err(SpectraBridgeError::failure(
                        "Input changed or was spent; build and review again",
                    ));
                }
                Ok(BTreeSet::from([(txid, *vout)]))
            }
            _ => Ok(BTreeSet::new()),
        }
    }

    /// Before a replacement is signed and before its first broadcast: what
    /// it evicts, read again ([`Self::evicted_by_replacing`], which refuses
    /// a replacement that would evict more than nodes relay or a
    /// transaction a confirmed one spends), is still paid for by its fee.
    /// Once a node has taken the replacement, the indexer no longer knows
    /// the transaction it replaced and cannot list what that evicts: a
    /// signed replacement the indexer already serves has replaced it, and
    /// passes. Any other send passes.
    pub(super) async fn validate_replacement_state(
        &self,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        let (
            PreparedPayload::AccountTransfer(prepared),
            Some(WalletOperation::ReplaceTransaction { replaced, .. }),
        ) = (&stored.prepared, &stored.view.operation)
        else {
            return Ok(());
        };
        let chain = stored.view.chain_id;
        let sends = self.signed_sends(&stored.view.wallet_id, chain).await?;
        let original = sends
            .iter()
            .find(|send| {
                send.view
                    .transaction_hash
                    .as_deref()
                    .is_some_and(|hash| hash.eq_ignore_ascii_case(replaced))
            })
            .ok_or_else(|| {
                SpectraBridgeError::invalid(
                    "Only a pending Bitcoin send can be sped up or cancelled",
                )
            })?;
        let evicted = match self.evicted_by_replacing(original).await {
            Ok(evicted) => evicted,
            Err(error) => {
                if stored.submission.is_some() {
                    let txid: Txid = signed_transaction(stored)?.compute_txid().into();
                    let served = self
                        .utxo_client(chain, &[EndpointCapability::Utxo])
                        .await?
                        .fetch_verified_transaction(txid)
                        .await;
                    if served.is_ok() {
                        return Ok(());
                    }
                }
                return Err(error);
            }
        };
        if prepared.fee < replacement_minimum_fee(&evicted, estimated_vsize(prepared)?) {
            return Err(SpectraBridgeError::invalid(
                "Network fee changed; build and review again",
            ));
        }
        Ok(())
    }

    /// What replacing `original`'s transaction evicts: it, every unconfirmed
    /// transaction the indexer lists spending it in turn, and every pending
    /// send of the wallet's own doing so, which an indexer may not list yet;
    /// each with its fee, its weight and which of the others it spends. A
    /// replacement that would evict more than nodes relay is refused, as is
    /// one of a transaction a confirmed one spends.
    async fn evicted_by_replacing(
        &self,
        original: &StoredSend,
    ) -> Result<Evicted, SpectraBridgeError> {
        let chain = original.view.chain_id;
        let PreparedPayload::AccountTransfer(replaced) = &original.prepared else {
            return Err(SpectraBridgeError::invalid(
                "Only a pending Bitcoin send can be sped up or cancelled",
            ));
        };
        let signed = signed_transaction(original)?;
        let txid: Txid = signed.compute_txid().into();
        let listed = self
            .utxo_client(chain, &[EndpointCapability::Utxo])
            .await?
            .fetch_descendants(txid, signed.output.len(), MAX_REPLACEMENT_CANDIDATES - 1)
            .await?;
        if listed.iter().any(|descendant| descendant.confirmed) {
            return Err(SpectraBridgeError::failure(
                "The transaction is confirmed; there is nothing to replace",
            ));
        }
        let mut descendants: BTreeMap<Txid, (u64, u64, BTreeSet<Txid>)> = listed
            .into_iter()
            .map(|descendant| {
                (
                    descendant.txid,
                    (descendant.fee, descendant.weight, descendant.spends),
                )
            })
            .collect();
        let sends = self.signed_sends(&original.view.wallet_id, chain).await?;
        let mut from: BTreeSet<Txid> = descendants.keys().copied().collect();
        from.insert(txid);
        for (send, hash) in self.pending_spenders(&sends, from).await? {
            let PreparedPayload::AccountTransfer(prepared) = &send.prepared else {
                continue;
            };
            let weight = signed_transaction(send)?.weight().to_wu();
            let spends = prepared
                .inputs
                .iter()
                .map(|input| input.utxo.txid)
                .collect();
            descendants.insert(hash, (prepared.fee, weight, spends));
        }
        if descendants.len() >= MAX_REPLACEMENT_CANDIDATES {
            return Err(SpectraBridgeError::refused(
                "Nodes refuse a replacement that evicts more than %@ transactions, counting those that spend the one replaced.",
                [MAX_REPLACEMENT_CANDIDATES],
            ));
        }
        let position: BTreeMap<Txid, usize> = std::iter::once(txid)
            .chain(descendants.keys().copied())
            .enumerate()
            .map(|(position, txid)| (txid, position))
            .collect();
        Ok(descendants.into_values().fold(
            Evicted::alone(replaced.fee, signed.weight().to_wu()),
            |evicted, (fee, weight, spends)| {
                let spends: Vec<usize> = spends
                    .iter()
                    .filter_map(|txid| position.get(txid).copied())
                    .collect();
                evicted.with(fee, weight, &spends)
            },
        ))
    }

    /// The wallet's signed sends on `chain`.
    async fn signed_sends(
        &self,
        wallet_id: &str,
        chain: Chain,
    ) -> Result<Vec<StoredSend>, SpectraBridgeError> {
        let db = self.bound_database().await?;
        let wallet = wallet_id.to_string();
        tokio::task::spawn_blocking(move || {
            crate::wallet_db::signed_sends_for_wallet(&db, chain, &wallet)
        })
        .await
        .map_err(SpectraBridgeError::failure)?
        .map_err(Into::into)
    }

    /// The pending account transfers among `sends` that spend an output of
    /// a transaction in `from`, or of one another so found, each with its
    /// txid: what a replacement of `from` evicts of the wallet's own.
    async fn pending_spenders<'a>(
        &self,
        sends: &'a [StoredSend],
        from: BTreeSet<Txid>,
    ) -> Result<Vec<(&'a StoredSend, Txid)>, SpectraBridgeError> {
        let mut spends = Vec::new();
        let mut pending = Vec::new();
        for send in sends {
            let PreparedPayload::AccountTransfer(prepared) = &send.prepared else {
                continue;
            };
            let Some(txid) = send
                .view
                .transaction_hash
                .as_deref()
                .and_then(|hash| hash.parse::<Txid>().ok())
            else {
                continue;
            };
            if self
                .history_record(&send.view.id)
                .await?
                .is_none_or(|record| record.status != TransactionStatus::Pending)
            {
                continue;
            }
            spends.push((
                txid,
                prepared
                    .inputs
                    .iter()
                    .map(|input| input.utxo.txid)
                    .collect(),
            ));
            pending.push(send);
        }
        Ok(spending(&spends, from)
            .into_iter()
            .map(|index| (pending[index], spends[index].0))
            .collect())
    }

    /// Mark the wallet's pending record of `replaced` failed, replaced by
    /// `replacement`, once a node has accepted the replacement; and each
    /// pending send of the wallet's spending its outputs, directly or
    /// through another, which the replacement evicts with it, failed for
    /// that ancestor's replacement.
    pub(super) async fn mark_replaced(
        &self,
        wallet_id: &str,
        chain: Chain,
        replaced: &str,
        replacement: String,
    ) -> Result<(), SpectraBridgeError> {
        let artifacts = self.signed_sends(wallet_id, chain).await?;
        let mut evicted: Vec<(&StoredSend, TransactionFailure)> = artifacts
            .iter()
            .filter(|artifact| {
                artifact
                    .view
                    .transaction_hash
                    .as_deref()
                    .is_some_and(|hash| hash.eq_ignore_ascii_case(replaced))
            })
            .map(|artifact| {
                let failure = TransactionFailure::Replaced {
                    transaction_hash: replacement.clone(),
                };
                (artifact, failure)
            })
            .collect();
        if let Ok(txid) = replaced.parse::<Txid>() {
            evicted.extend(
                self.pending_spenders(&artifacts, BTreeSet::from([txid]))
                    .await?
                    .into_iter()
                    .map(|(send, _)| {
                        let failure = TransactionFailure::AncestorReplaced {
                            transaction_hash: replacement.clone(),
                        };
                        (send, failure)
                    }),
            );
        }
        for (artifact, failure) in evicted {
            if let Some(mut record) = self.history_record(&artifact.view.id).await?
                && record.status == TransactionStatus::Pending
            {
                record.status = TransactionStatus::Failed;
                record.failure_reason = Some(failure);
                self.save_send_record(record).await?;
            }
        }
        Ok(())
    }
}

/// A signed artifact's transaction, from its bytes.
fn signed_transaction(stored: &StoredSend) -> Result<bitcoin::Transaction, SpectraBridgeError> {
    let raw = hex::decode(
        stored
            .submission
            .as_ref()
            .ok_or_else(|| SpectraBridgeError::failure("Missing signed transaction"))?
            .payload
            .raw_hex()?,
    )?;
    bitcoin::consensus::deserialize(&raw)
        .map_err(|_| SpectraBridgeError::failure("The signed transaction does not decode"))
}
