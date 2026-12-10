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
use std::collections::BTreeSet;

/// Bitcoin Core's incremental relay fee before version 30, in sat/vB: a
/// replacement pays at least the replaced fee and this much again for each
/// of its own virtual bytes. Version 30 lowered its default to 0.1; the
/// older floor relays on both.
const INCREMENTAL_RELAY_FEE: u64 = 1;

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

/// The least fee a replacement of `vsize` pays for a transaction that paid
/// `replaced_fee` over `replaced_vsize` (BIP-125 rules 3, 4 and 6): the
/// replaced fee and the incremental relay fee over its own size, and a
/// higher rate.
pub(super) fn replacement_minimum_fee(replaced_fee: u64, replaced_vsize: u64, vsize: u64) -> u64 {
    let relay = replaced_fee.saturating_add(vsize.saturating_mul(INCREMENTAL_RELAY_FEE));
    let higher_rate =
        u128::from(replaced_fee) * u128::from(vsize) / u128::from(replaced_vsize.max(1)) + 1;
    relay.max(u64::try_from(higher_rate).unwrap_or(u64::MAX))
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
        let replaced_vsize = signed_vsize(&original)?;
        let policy = self.account_fee_policy(chain, Some(fee_rate)).await?;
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
        let vsize = crate::send::bitcoin::estimate_vsize(
            prepared
                .inputs
                .iter()
                .map(|input| input.utxo.script_pubkey.as_slice()),
            prepared.outputs.iter().map(|(script, _)| script.len()),
        )?;
        let minimum = replacement_minimum_fee(replaced.fee, replaced_vsize, vsize);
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
    /// replaced transaction's inputs, while it is still unconfirmed; a
    /// child's is its parent's output, still unconfirmed, unspent and plain.
    /// Every other input is confirmed and checked as any send's.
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

    /// Mark the wallet's pending record of `replaced` failed, replaced by
    /// `replacement`, once a node has accepted the replacement.
    pub(super) async fn mark_replaced(
        &self,
        wallet_id: &str,
        chain: Chain,
        replaced: &str,
        replacement: String,
    ) -> Result<(), SpectraBridgeError> {
        let db = self.bound_database().await?;
        let wallet = wallet_id.to_string();
        let artifacts = tokio::task::spawn_blocking(move || {
            crate::wallet_db::signed_sends_for_wallet(&db, chain, &wallet)
        })
        .await
        .map_err(SpectraBridgeError::failure)??;
        for artifact in artifacts.iter().filter(|artifact| {
            artifact
                .view
                .transaction_hash
                .as_deref()
                .is_some_and(|hash| hash.eq_ignore_ascii_case(replaced))
        }) {
            if let Some(mut record) = self.history_record(&artifact.view.id).await?
                && record.status == TransactionStatus::Pending
            {
                record.status = TransactionStatus::Failed;
                record.failure_reason = Some(TransactionFailure::Replaced {
                    transaction_hash: replacement.clone(),
                });
                self.save_send_record(record).await?;
            }
        }
        Ok(())
    }
}

/// The virtual size of a signed artifact's transaction, from its bytes.
fn signed_vsize(stored: &StoredSend) -> Result<u64, SpectraBridgeError> {
    let raw = hex::decode(
        stored
            .submission
            .as_ref()
            .ok_or_else(|| SpectraBridgeError::failure("Missing signed transaction"))?
            .payload
            .raw_hex()?,
    )?;
    let tx: bitcoin::Transaction = bitcoin::consensus::deserialize(&raw)
        .map_err(|_| SpectraBridgeError::failure("The signed transaction does not decode"))?;
    Ok(tx.vsize() as u64)
}
