//! Bitcoin staking through Babylon Genesis: a Bitcoin wallet locks bitcoin
//! in a Taproot output only its key, a covenant committee and a finality
//! provider can spend, registered on Babylon by a Babylon Genesis wallet,
//! which pays the registration's fee and receives the rewards.
//!
//! A stake is registered before its staking transaction is on Bitcoin
//! (Babylon's pre-staking registration): the registration carries the
//! staking transaction and the staker's pre-signed slashing transactions,
//! the covenant committee signs, and only then is the staking transaction
//! broadcast. The scripts and transactions are in [`script`] and [`tx`];
//! what a reviewed artifact holds is [`PreparedBabylon`].

pub(crate) mod pop;
pub(crate) mod registration;
pub(crate) mod script;
pub(crate) mod tx;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::api::cosmos_rest::{BabylonStakingParams, CosmosClient};
use crate::api::error::ApiError;
use crate::api::utxo::Txid;
use crate::registry::Chain;
use crate::send::error::SendError;
use crate::send::stages::{UtxoPreparedInput, UtxoSendSource};
use crate::staking::StakingValidator;

pub(crate) use tx::WithdrawalPath;

/// How far below Babylon's newest block the active set is read: the
/// newest has no voting power table yet.
pub(crate) const ACTIVE_SET_LAG: u64 = 10;

/// Whether the address of `script` stakes. Only a native SegWit or Taproot
/// address does: a legacy or nested SegWit input's signature is part of
/// its transaction's id, so the staking transaction Babylon registered
/// would not be the one that confirms, and Babylon would never see the
/// stake.
pub(crate) fn stakes_from(script: &[u8]) -> bool {
    let script = bitcoin::Script::from_bytes(script);
    script.is_p2wpkh() || script.is_p2tr()
}

/// Whether `key`, a staker's x-only key, is the one `script` pays: the
/// Taproot output its BIP-86 tweak makes, or the native SegWit output of
/// either of its compressed forms.
pub(crate) fn key_pays(key: &[u8; 32], script: &[u8]) -> bool {
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let script = bitcoin::Script::from_bytes(script);
    let Ok(x_only) = bitcoin::XOnlyPublicKey::from_slice(key) else {
        return false;
    };
    if script.is_p2tr() {
        return bitcoin::ScriptBuf::new_p2tr(&secp, x_only, None).as_script() == script;
    }
    script.is_p2wpkh()
        && [
            bitcoin::secp256k1::Parity::Even,
            bitcoin::secp256k1::Parity::Odd,
        ]
        .into_iter()
        .any(|parity| {
            let key = bitcoin::CompressedPublicKey(x_only.public_key(parity));
            bitcoin::ScriptBuf::new_p2wpkh(&key.wpubkey_hash()).as_script() == script
        })
}

/// Whether the Bitcoin address `address` stakes ([`stakes_from`]).
pub(crate) fn address_stakes(address: &str) -> bool {
    address
        .parse::<bitcoin::Address<bitcoin::address::NetworkUnchecked>>()
        .ok()
        .and_then(|address| address.require_network(bitcoin::Network::Bitcoin).ok())
        .is_some_and(|address| stakes_from(address.script_pubkey().as_bytes()))
}

/// A covenant member's signature over an unbonding transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CovenantSignature {
    pub key: [u8; 32],
    #[serde(with = "hex::serde")]
    pub signature: [u8; 64],
}

/// The terms one delegation's scripts and transactions follow, from the
/// parameters version it was registered under.
pub(crate) fn terms(
    params: &BabylonStakingParams,
    staker: [u8; 32],
    finality_providers: Vec<[u8; 32]>,
    staking_time: u32,
) -> Result<tx::DelegationTerms, SendError> {
    let blocks = |blocks: u32| {
        u16::try_from(blocks)
            .map_err(|_| SendError::invalid("A Babylon lock exceeds 65,535 blocks"))
    };
    let slashing_rate = params
        .slashing_rate
        .parse::<f64>()
        .map_err(|_| SendError::invalid("Invalid slashing rate"))?;
    Ok(tx::DelegationTerms {
        keys: script::DelegationKeys {
            staker,
            finality_providers,
            covenants: params.covenant_keys.clone(),
            quorum: params.covenant_quorum,
            staking_time: blocks(staking_time)?,
            unbonding_time: blocks(params.unbonding_time)?,
        },
        slashing_script: params.slashing_script.clone(),
        slashing_rate,
        min_slashing_fee: params.min_slashing_fee,
        unbonding_fee: params.unbonding_fee,
    })
}

/// A reviewed Babylon staking action on a Bitcoin wallet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum PreparedBabylon {
    Stake(Box<PreparedBabylonStake>),
    Unbond(Box<PreparedBabylonUnbond>),
    Withdraw(Box<PreparedBabylonWithdraw>),
}

/// The staker: the wallet's own address whose key signs as the staker,
/// and that key in x-only form.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Staker {
    pub source: UtxoSendSource,
    pub key: [u8; 32],
}

/// A new stake and its registration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PreparedBabylonStake {
    pub params: BabylonStakingParams,
    pub staker: Staker,
    pub finality_provider: [u8; 32],
    pub staking_time: u32,
    pub amount: u64,
    /// The plain coins the staking transaction spends.
    pub inputs: Vec<UtxoPreparedInput>,
    /// The change back to the wallet, and its script; none when it would
    /// be dust.
    pub change_script: Vec<u8>,
    pub change: u64,
    /// The staking transaction's fee, in satoshis, and its rate.
    pub fee: u64,
    pub fee_rate: String,
    pub registration: PreparedRegistration,
}

/// The Babylon Genesis transaction that registers a stake.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct PreparedRegistration {
    /// The Babylon Genesis wallet that signs it, pays its fee and receives
    /// the stake's rewards.
    pub wallet_id: String,
    pub sender: String,
    pub chain_id: String,
    pub account_number: u64,
    pub sequence: u64,
    pub gas_limit: u64,
    #[serde(with = "crate::amount::units_u128")]
    pub fee: u128,
}

/// The unbonding of an active stake.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PreparedBabylonUnbond {
    pub params: BabylonStakingParams,
    pub staker: Staker,
    pub finality_providers: Vec<[u8; 32]>,
    pub staking_time: u32,
    pub staking_txid: Txid,
    pub staking_index: u32,
    pub staking_value: u64,
    /// A quorum of the committee's signatures, each checked against the
    /// unbonding transaction.
    pub covenant_signatures: Vec<CovenantSignature>,
}

/// A withdrawal of a stake's bitcoin once its lock has passed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PreparedBabylonWithdraw {
    pub params: BabylonStakingParams,
    pub staker: Staker,
    pub finality_providers: Vec<[u8; 32]>,
    pub staking_time: u32,
    pub path: WithdrawalPath,
    pub txid: Txid,
    pub index: u32,
    pub value: u64,
    pub fee: u64,
    pub fee_rate: String,
}

fn outpoint(txid: Txid, vout: u32) -> bitcoin::OutPoint {
    bitcoin::OutPoint {
        txid: txid.into(),
        vout,
    }
}

impl PreparedBabylon {
    /// What the action's Bitcoin transaction pays, in satoshis.
    pub(crate) fn network_fee(&self) -> u64 {
        match self {
            Self::Stake(stake) => stake.fee,
            Self::Unbond(unbond) => unbond.params.unbonding_fee,
            Self::Withdraw(withdraw) => withdraw.fee,
        }
    }
}

impl PreparedBabylonStake {
    /// The stake's terms as its review shows them.
    pub(crate) fn review_terms(&self) -> crate::staking::BitcoinStakeTerms {
        crate::staking::BitcoinStakeTerms {
            staking_blocks: self.staking_time,
            unbonding_blocks: self.params.unbonding_time,
            unbonding_fee: crate::amount::decimal::from_units(
                u128::from(self.params.unbonding_fee),
                u32::from(Chain::Bitcoin.native_decimals()),
            ),
            slashing_rate: crate::amount::decimal::canonical(&self.params.slashing_rate)
                .unwrap_or_else(|| self.params.slashing_rate.clone()),
            registration_address: self.registration.sender.clone(),
            registration_fee: crate::amount::decimal::from_units(
                self.registration.fee,
                u32::from(Chain::Babylon.native_decimals()),
            ),
        }
    }

    pub(crate) fn terms(&self) -> Result<tx::DelegationTerms, SendError> {
        terms(
            &self.params,
            self.staker.key,
            vec![self.finality_provider],
            self.staking_time,
        )
    }

    /// The staking transaction, unsigned: what the registration carries.
    pub(crate) fn staking_transaction(&self) -> Result<bitcoin::Transaction, SendError> {
        let staking = bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(self.amount),
            script_pubkey: self.terms()?.staking_output()?.script_pubkey(),
        };
        let change = (self.change > 0).then(|| bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(self.change),
            script_pubkey: bitcoin::ScriptBuf::from_bytes(self.change_script.clone()),
        });
        tx::staking_transaction(
            &self
                .inputs
                .iter()
                .map(|input| outpoint(input.utxo.txid, input.utxo.vout))
                .collect::<Vec<_>>(),
            staking,
            change,
        )
    }

    /// The staking transaction's id, which names the stake everywhere.
    pub(crate) fn staking_txid(&self) -> Result<Txid, SendError> {
        Ok(self.staking_transaction()?.compute_txid().into())
    }

    /// Everything spent adds up: the inputs pay the stake, the change and
    /// the fee, the staking amount is within the parameters, and only a
    /// native SegWit or Taproot staker stakes.
    pub(crate) fn validate(&self) -> Result<(), SendError> {
        let total = self
            .inputs
            .iter()
            .try_fold(0u64, |sum, input| sum.checked_add(input.utxo.value));
        let spent = self
            .amount
            .checked_add(self.change)
            .and_then(|sum| sum.checked_add(self.fee));
        if total.is_none() || total != spent {
            return Err(SendError::invalid(
                "Staking inputs do not pay the stake, change and fee",
            ));
        }
        if !stakes_from(&self.staker.source.script_pubkey)
            || self
                .inputs
                .iter()
                .any(|input| !stakes_from(&input.utxo.script_pubkey))
        {
            return Err(SendError::invalid(
                "Only a native SegWit or Taproot wallet stakes through Babylon",
            ));
        }
        if self.amount < self.params.min_staking_value
            || self.amount > self.params.max_staking_value
        {
            return Err(SendError::invalid(
                "Staking amount is outside Babylon's bounds",
            ));
        }
        if self.staking_time < self.params.min_staking_time
            || self.staking_time > self.params.max_staking_time
        {
            return Err(SendError::invalid(
                "Staking time is outside Babylon's bounds",
            ));
        }
        let terms = self.terms()?;
        let staking = outpoint(self.staking_txid()?, 0);
        terms.staking_slashing(staking, self.amount)?;
        terms.unbonding_slashing(&terms.unbonding_transaction(staking, self.amount)?)?;
        Ok(())
    }
}

impl PreparedBabylonStake {
    /// `MsgCreateBTCDelegation` for this stake: the staking transaction,
    /// the unbonding transaction, both slashing transactions with the
    /// staker's signatures and the proof of possession over the
    /// registering address, all by `staker`, the staker's key. Every
    /// signature is deterministic, so the message signed is the one
    /// simulated at the review.
    pub(crate) fn registration_message(
        &self,
        staker: &bitcoin::secp256k1::SecretKey,
    ) -> Result<Vec<u8>, SendError> {
        let secp = bitcoin::secp256k1::Secp256k1::signing_only();
        if staker.x_only_public_key(&secp).0.serialize() != self.staker.key {
            return Err(SendError::invalid(
                "The staker's key does not sign this stake",
            ));
        }
        let terms = self.terms()?;
        let staking = self.staking_transaction()?;
        let outpoint = bitcoin::OutPoint {
            txid: staking.compute_txid(),
            vout: 0,
        };
        let unbonding = terms.unbonding_transaction(outpoint, self.amount)?;
        let slashing = terms.staking_slashing(outpoint, self.amount)?;
        let unbonding_slashing = terms.unbonding_slashing(&unbonding)?;
        let serialize = bitcoin::consensus::encode::serialize::<bitcoin::Transaction>;
        registration::Registration {
            staker_address: &self.registration.sender,
            pop_address: &self.staker.source.address,
            pop_signature: pop::sign(
                staker,
                bitcoin::Script::from_bytes(&self.staker.source.script_pubkey).is_p2tr(),
                self.registration.sender.as_bytes(),
            )?,
            staker_key: self.staker.key,
            finality_providers: &[self.finality_provider],
            staking_time: self.staking_time,
            staking_value: self.amount,
            staking_tx: serialize(&staking),
            slashing_tx: serialize(&slashing.transaction),
            slashing_signature: tx::sign(staker, slashing.sighash()?),
            unbonding_time: self.params.unbonding_time,
            unbonding_value: unbonding.output[0].value.to_sat(),
            unbonding_tx: serialize(&unbonding),
            unbonding_slashing_tx: serialize(&unbonding_slashing.transaction),
            unbonding_slashing_signature: tx::sign(staker, unbonding_slashing.sighash()?),
        }
        .encode()
    }

    /// The Babylon Genesis transaction carrying `message`, at the reviewed
    /// account sequence, gas and fee.
    pub(crate) fn registration_transaction(
        &self,
        message: Vec<u8>,
    ) -> Result<crate::send::cosmos::CosmosTransaction<'_>, SendError> {
        let network = Chain::Babylon.cosmos_network()?;
        Ok(crate::send::cosmos::CosmosTransaction {
            chain_id: &self.registration.chain_id,
            denom: network.denom,
            sender: &self.registration.sender,
            messages: vec![crate::send::cosmos::proto::Any {
                type_url: registration::MSG_CREATE_BTC_DELEGATION.into(),
                value: message,
            }],
            memo: "",
            timeout_height: 0,
            account_number: self.registration.account_number,
            sequence: self.registration.sequence,
            gas_limit: self.registration.gas_limit,
            fee: self.registration.fee,
        })
    }
}

impl PreparedBabylonUnbond {
    pub(crate) fn terms(&self) -> Result<tx::DelegationTerms, SendError> {
        terms(
            &self.params,
            self.staker.key,
            self.finality_providers.clone(),
            self.staking_time,
        )
    }

    pub(crate) fn spend(&self) -> Result<tx::ScriptSpend, SendError> {
        self.terms()?.unbonding(
            outpoint(self.staking_txid, self.staking_index),
            self.staking_value,
        )
    }
}

impl PreparedBabylonWithdraw {
    pub(crate) fn spend(&self) -> Result<tx::ScriptSpend, SendError> {
        terms(
            &self.params,
            self.staker.key,
            self.finality_providers.clone(),
            self.staking_time,
        )?
        .withdrawal(
            self.path,
            outpoint(self.txid, self.index),
            self.value,
            bitcoin::ScriptBuf::from_bytes(self.staker.source.script_pubkey.clone()),
            self.fee,
        )
    }
}

/// Exactly a quorum of `signatures` that verify over `digest` under the
/// parameters' committee, in the order the chain lists them; `None` while
/// fewer than a quorum do.
pub(crate) fn covenant_quorum(
    params: &BabylonStakingParams,
    signatures: &[crate::api::cosmos_rest::CovenantSignature],
    digest: [u8; 32],
) -> Option<Vec<CovenantSignature>> {
    let mut chosen: Vec<CovenantSignature> = Vec::new();
    for signature in signatures {
        if chosen.len() == params.covenant_quorum as usize {
            break;
        }
        if params.covenant_keys.contains(&signature.key)
            && !chosen.iter().any(|kept| kept.key == signature.key)
            && tx::verifies(&signature.key, &signature.signature, digest)
        {
            chosen.push(CovenantSignature {
                key: signature.key,
                signature: signature.signature,
            });
        }
    }
    (chosen.len() == params.covenant_quorum as usize).then_some(chosen)
}

/// The finality providers a stake may name: those in Babylon's active set
/// with voting power, neither jailed, slashed nor removed, the most
/// powerful first.
pub(crate) async fn fetch_validators(
    endpoints: Vec<String>,
) -> Result<Vec<StakingValidator>, ApiError> {
    let client = CosmosClient::new(Arc::new(endpoints));
    let height = client
        .fetch_latest_height()
        .await?
        .saturating_sub(ACTIVE_SET_LAG);
    let active: BTreeMap<[u8; 32], u64> = client
        .fetch_active_finality_providers(height)
        .await?
        .into_iter()
        .filter(|provider| !provider.jailed && provider.voting_power > 0)
        .map(|provider| (provider.btc_key, provider.voting_power))
        .collect();
    let tip = client.fetch_babylon_btc_tip().await?;
    let params = client.fetch_babylon_params_at(tip).await?;
    let mut providers: Vec<_> = client
        .fetch_finality_providers()
        .await?
        .into_iter()
        .filter(|provider| !provider.slashed && !provider.jailed && !provider.soft_deleted)
        .filter_map(|provider| Some((*active.get(&provider.btc_key)?, provider)))
        .collect();
    providers.sort_by(|(a, x), (b, y)| b.cmp(a).then_with(|| x.btc_key.cmp(&y.btc_key)));
    Ok(providers
        .into_iter()
        .map(|(power, provider)| {
            let identifier = hex::encode(provider.btc_key);
            StakingValidator {
                display_name: if provider.moniker.trim().is_empty() {
                    format!("Provider {}", super::short_id(&identifier))
                } else {
                    provider.moniker
                },
                identifier,
                commission: provider.commission.parse().ok(),
                total_stake_smallest_unit: Some(power.to_string()),
                is_active: true,
                tags: vec![],
                min_delegation_smallest_unit: Some(params.min_staking_value.to_string()),
                uptime_pct: None,
                website: Some(provider.website).filter(|site| !site.is_empty()),
                description: Some(provider.details).filter(|details| !details.is_empty()),
            }
        })
        .collect())
}
