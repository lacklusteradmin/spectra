//! Bitcoin staking through Babylon Genesis. A stake is a Bitcoin
//! transaction from the wallet's plain coins to a Taproot output its key, a
//! covenant committee and a finality provider lock, registered on Babylon
//! Genesis by a Babylon Genesis wallet of the user's, which pays the
//! registration's fee and receives the rewards. The registration goes first:
//! the staking transaction reaches Bitcoin only once Babylon holds it and
//! the committee has signed its unbonding and slashing transactions.
//!
//! A position is a stake Babylon holds, named by its staking transaction's
//! id, found among the wallet's own reviewed stakes and, after a restore,
//! its outgoing Bitcoin transactions to Taproot addresses. Its bitcoin
//! stands in one of three outputs (the staking output, the unbonding output
//! or a slashing transaction's change), each withdrawn by the staker alone
//! once its lock has passed.
use super::send_stage::cosmos::{existing_account, gas_limit, gas_price};
use super::send_stage::utxo::{FeePolicy, change_dust, select};
use super::*;
use crate::api::cosmos_rest::{
    BabylonStakingParams, BtcDelegation, CosmosClient, DelegationStatus,
};
use crate::api::utxo::{Txid, UtxoClient};
use crate::send::payload::{PreparedSubmission, SignedPayload};
use crate::send::stages::{PreparedPayload, StoredSend};
use crate::staking::babylon::{
    PreparedBabylon, PreparedBabylonStake, PreparedBabylonUnbond, PreparedBabylonWithdraw,
    PreparedRegistration, Staker, WithdrawalPath, stakes_from, tx,
};
use crate::staking::{StakingAction, StakingPosition, StakingPositionStatus, StakingRequest};
use crate::store::wallet_domain::WalletState;
use bitcoin::secp256k1::SecretKey;
use std::collections::BTreeMap;
use std::str::FromStr as _;
use zeroize::Zeroizing;

/// Bitcoin's decimals, in which a stake's amounts are written.
const BTC_DECIMALS: u32 = 8;

/// The most gas a Babylon Genesis node's mempool admits a transaction
/// asking for (`DefaultMaxGasWantedPerTx`, which `GasLimitDecorator`
/// checks in `CheckTx`). A registration is simulated with it and its gas
/// limit capped at it: a limit above it never reaches a block, so a
/// simulation saying a registration uses more is refused rather than paid
/// for. Registrations on Babylon Genesis used 1.2 to 1.5 million from
/// October to December 2026.
const MAX_GAS_WANTED: u64 = 10_000_000;

/// How many of the wallet's newest outgoing transactions Babylon is asked
/// about when its stakes are read, and how many of those questions are in
/// flight at once.
const DISCOVERY_LIMIT: usize = 20;
const LOOKUPS_IN_FLIGHT: usize = 8;

/// Where a stake's bitcoin stands on Bitcoin.
enum Holding {
    /// The staking transaction is not on Bitcoin, or not seen yet.
    Unsent,
    /// In the output a withdrawal by `path` spends, from the block
    /// `unlocks_at` on, or not yet confirmed.
    Locked {
        path: WithdrawalPath,
        txid: Txid,
        index: u32,
        value: u64,
        unlocks_at: Option<u64>,
    },
    /// Withdrawn.
    Gone,
}

/// The 32-byte key `text` spells in hex, or a refusal.
fn x_only_key(text: &str) -> Result<[u8; 32], SpectraBridgeError> {
    hex::decode(text)
        .ok()
        .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
        .ok_or_else(|| SpectraBridgeError::invalid("Choose a finality provider by its key"))
}

/// The address of `script` on Bitcoin.
fn address_of(script: &bitcoin::Script) -> Result<String, SpectraBridgeError> {
    bitcoin::Address::from_script(script, bitcoin::Network::Bitcoin)
        .map(|address| address.to_string())
        .map_err(|_| SpectraBridgeError::failure("A stake's output has no address"))
}

/// The terms a delegation Babylon holds was registered under, and its
/// staking transaction, refused unless that transaction is `txid` and
/// locks the delegation's bitcoin as its terms say.
fn delegation_terms(
    delegation: &BtcDelegation,
    params: &BabylonStakingParams,
    txid: Txid,
) -> Result<(tx::DelegationTerms, bitcoin::Transaction), SpectraBridgeError> {
    let terms = crate::staking::babylon::terms(
        params,
        delegation.staker_key,
        delegation.finality_providers.clone(),
        delegation.staking_time,
    )?;
    let staking: bitcoin::Transaction = bitcoin::consensus::deserialize(&delegation.staking_tx)
        .map_err(|_| {
            SpectraBridgeError::failure("Babylon returned an unreadable staking transaction")
        })?;
    let locks = staking
        .output
        .get(delegation.staking_output_index as usize)
        .is_some_and(|output| {
            output.value.to_sat() == delegation.total
                && terms
                    .staking_output()
                    .is_ok_and(|tree| tree.script_pubkey() == output.script_pubkey)
        });
    if Txid::from(staking.compute_txid()) != txid || !locks {
        return Err(SpectraBridgeError::failure(
            "Babylon reports a stake its own terms do not lock",
        ));
    }
    Ok((terms, staking))
}

impl WalletService {
    /// A client of Babylon Genesis's nodes that answer `needs`.
    async fn babylon_client(
        &self,
        needs: &[EndpointCapability],
    ) -> Result<CosmosClient, SpectraBridgeError> {
        Ok(CosmosClient::new(
            self.endpoints_for(Chain::Babylon, needs).await?,
        ))
    }

    /// The staker: the wallet's own address, its key and the key's x-only
    /// form, refused unless the address is a native SegWit or Taproot one.
    fn babylon_staker(
        owner: &str,
        signer: &super::send_identity::ResolvedSendIdentity,
    ) -> Result<(Staker, SecretKey), SpectraBridgeError> {
        let source = signer
            .account_utxo_sources
            .iter()
            .find(|source| source.source.address == owner)
            .ok_or_else(|| SpectraBridgeError::invalid("The wallet's own address has no key"))?;
        if !stakes_from(&source.source.script_pubkey) {
            return Err(SpectraBridgeError::invalid(
                "Only a native SegWit or Taproot Bitcoin wallet stakes through Babylon",
            ));
        }
        let bytes = Zeroizing::new(hex::decode(source.private_key_hex.as_str())?);
        let secret = SecretKey::from_slice(&bytes).map_err(SpectraBridgeError::invalid)?;
        let key = secret
            .x_only_public_key(&bitcoin::secp256k1::Secp256k1::signing_only())
            .0
            .serialize();
        Ok((
            Staker {
                source: source.source.clone(),
                key,
            },
            secret,
        ))
    }

    /// The Babylon Genesis wallet that registers a stake: one of the user's,
    /// on Babylon Genesis, that signs.
    async fn registration_wallet(
        &self,
        wallet_id: &str,
    ) -> Result<(WalletState, String), SpectraBridgeError> {
        let wallet = self.stored_wallet(wallet_id).await?;
        let address = wallet
            .address
            .clone()
            .filter(|_| wallet.chain_id == Chain::Babylon && !wallet.signing.is_watch_only());
        address.map(|address| (wallet, address)).ok_or_else(|| {
            SpectraBridgeError::invalid(
                "Choose a Babylon Genesis wallet that signs to register the stake",
            )
        })
    }

    /// A finality provider a stake may name: registered, in the active set
    /// with voting power, and neither jailed, slashed nor removed.
    async fn check_finality_provider(
        &self,
        client: &CosmosClient,
        key: &[u8; 32],
    ) -> Result<(), SpectraBridgeError> {
        let refused =
            || SpectraBridgeError::invalid("This finality provider is not active; choose another");
        let provider = client
            .fetch_finality_provider(key)
            .await?
            .ok_or_else(refused)?;
        if provider.slashed || provider.jailed || provider.soft_deleted {
            return Err(refused());
        }
        let height = client
            .fetch_latest_height()
            .await?
            .saturating_sub(crate::staking::babylon::ACTIVE_SET_LAG);
        if !client
            .fetch_active_finality_providers(height)
            .await?
            .iter()
            .any(|active| active.btc_key == *key && !active.jailed && active.voting_power > 0)
        {
            return Err(refused());
        }
        Ok(())
    }

    /// The staking parameters a stake registered now is held to: those in
    /// force at the Bitcoin height Babylon's light client has reached, while
    /// Babylon takes stakes from anyone.
    async fn current_babylon_params(
        &self,
        client: &CosmosClient,
    ) -> Result<BabylonStakingParams, SpectraBridgeError> {
        let params = client
            .fetch_babylon_params_at(client.fetch_babylon_btc_tip().await?)
            .await?;
        if client.fetch_latest_height().await? < params.allow_list_expiration_height {
            return Err(SpectraBridgeError::invalid(
                "Babylon Genesis takes stakes only from its allow list for now",
            ));
        }
        Ok(params)
    }

    /// The transaction `request` makes of the wallet's Bitcoin and the
    /// satoshis it concerns: a new stake, an unbonding or a withdrawal.
    pub(super) async fn prepare_babylon_staking(
        &self,
        request: &StakingRequest,
        owner: &str,
        signer: &super::send_identity::ResolvedSendIdentity,
    ) -> Result<(PreparedPayload, u64), SpectraBridgeError> {
        if request.action != StakingAction::Stake && request.registration_wallet_id.is_some() {
            return Err(SpectraBridgeError::invalid(
                "Only a new stake names a registering wallet",
            ));
        }
        let (staker, secret) = Self::babylon_staker(owner, signer)?;
        let (prepared, amount) = match request.action {
            StakingAction::Stake => {
                let stake = self.prepare_babylon_stake(request, staker, &secret).await?;
                let amount = stake.amount;
                (PreparedBabylon::Stake(Box::new(stake)), amount)
            }
            StakingAction::Unstake => {
                let unbond = self.prepare_babylon_unbond(request, staker).await?;
                let amount = unbond.staking_value;
                (PreparedBabylon::Unbond(Box::new(unbond)), amount)
            }
            StakingAction::Withdraw => {
                let withdraw = self.prepare_babylon_withdraw(request, staker).await?;
                let amount = withdraw.value;
                (PreparedBabylon::Withdraw(Box::new(withdraw)), amount)
            }
            StakingAction::ClaimRewards | StakingAction::DelegateVote => {
                return Err(SpectraBridgeError::invalid(
                    "A Bitcoin stake stakes, unbonds and withdraws",
                ));
            }
        };
        Ok((PreparedPayload::Babylon(prepared), amount))
    }

    async fn prepare_babylon_stake(
        &self,
        request: &StakingRequest,
        staker: Staker,
        secret: &SecretKey,
    ) -> Result<PreparedBabylonStake, SpectraBridgeError> {
        let chain = request.chain_id;
        if request.position_id.is_some() {
            return Err(SpectraBridgeError::invalid("A new stake names no position"));
        }
        let (wallet, sender) = self
            .registration_wallet(request.registration_wallet_id.as_deref().ok_or_else(|| {
                SpectraBridgeError::invalid(
                    "Choose the Babylon Genesis wallet that registers the stake",
                )
            })?)
            .await?;
        let finality_provider = x_only_key(
            request
                .validator_id
                .as_deref()
                .ok_or_else(|| SpectraBridgeError::invalid("Choose a finality provider"))?,
        )?;
        let amount = request
            .amount
            .as_deref()
            .and_then(|amount| crate::amount::decimal::to_units(amount, BTC_DECIMALS))
            .and_then(|units| u64::try_from(units).ok())
            .filter(|units| *units > 0)
            .ok_or_else(|| SpectraBridgeError::invalid("Staking amount is required"))?;
        let client = self.babylon_client(&[EndpointCapability::Staking]).await?;
        let params = self.current_babylon_params(&client).await?;
        if amount < params.min_staking_value || amount > params.max_staking_value {
            let (low, high) = (
                crate::amount::decimal::from_units(
                    u128::from(params.min_staking_value),
                    BTC_DECIMALS,
                ),
                crate::amount::decimal::from_units(
                    u128::from(params.max_staking_value),
                    BTC_DECIMALS,
                ),
            );
            return Err(SpectraBridgeError::refused(
                "Babylon takes stakes of %@ to %@ BTC.",
                [low.as_str(), high.as_str()],
            ));
        }
        self.check_finality_provider(&client, &finality_provider)
            .await?;
        // The longest stake the parameters allow.
        let staking_time = params.max_staking_time;
        let terms = crate::staking::babylon::terms(
            &params,
            staker.key,
            vec![finality_provider],
            staking_time,
        )?;
        let staking_script = terms.staking_output()?.script_pubkey().to_bytes();
        let FeePolicy::Rate(fee_rate) = self.account_fee_policy(chain, None).await? else {
            return Err(SpectraBridgeError::failure("Bitcoin pays by fee rate"));
        };
        let policy = FeePolicy::Rate(fee_rate.clone());
        let inputs: Vec<_> = self
            .account_inputs(chain, &request.wallet_id)
            .await?
            .into_iter()
            .filter(|input| stakes_from(&input.utxo.script_pubkey))
            .collect();
        let selection = select(
            Vec::new(),
            inputs,
            &[(staking_script, amount)],
            &policy,
            &staker.source.script_pubkey,
            change_dust(chain)?,
            None,
        )?;
        let network = Chain::Babylon.cosmos_network()?;
        let fees = self
            .babylon_client(&[EndpointCapability::Fee, EndpointCapability::Balance])
            .await?;
        let account = existing_account(&fees, Chain::Babylon, &sender).await?;
        let mut stake = PreparedBabylonStake {
            params,
            change_script: staker.source.script_pubkey.clone(),
            staker,
            finality_provider,
            staking_time,
            amount,
            inputs: selection.inputs,
            change: selection.change,
            fee: selection.fee,
            fee_rate,
            registration: PreparedRegistration {
                wallet_id: wallet.id.clone(),
                sender: sender.clone(),
                chain_id: network.chain_id.into(),
                account_number: account.account_number,
                sequence: account.sequence,
                gas_limit: MAX_GAS_WANTED,
                fee: 0,
            },
        };
        stake.validate()?;
        if client
            .fetch_btc_delegation(&stake.staking_txid()?.to_string())
            .await?
            .is_some()
        {
            return Err(SpectraBridgeError::invalid(
                "Babylon already holds this stake",
            ));
        }
        // Babylon runs the whole registration, signatures and proof of
        // possession included, in the simulation.
        let message = stake.registration_message(secret)?;
        let used = fees
            .simulate(&stake.registration_transaction(message)?.simulation_bytes())
            .await?;
        if used > MAX_GAS_WANTED {
            return Err(SpectraBridgeError::failure(format!(
                "The node says a registration uses {used} gas, above the {MAX_GAS_WANTED} Spectra pays for at most"
            )));
        }
        let limit = gas_limit(used)
            .ok_or_else(|| SpectraBridgeError::failure("Gas overflow"))?
            .min(MAX_GAS_WANTED);
        let fee = gas_price(&fees, Chain::Babylon)
            .await?
            .fee_for(limit)
            .ok_or_else(|| SpectraBridgeError::failure("Fee overflow"))?;
        if fees.fetch_spendable(Chain::Babylon, &sender).await? < fee {
            let required = crate::amount::decimal::from_units(
                fee,
                u32::from(Chain::Babylon.native_decimals()),
            );
            return Err(SpectraBridgeError::failed(
                "The Babylon Genesis wallet needs %@ BABY for the registration's fee.",
                [required.as_str()],
            ));
        }
        stake.registration.gas_limit = limit;
        stake.registration.fee = fee;
        Ok(stake)
    }

    /// The delegation a position names, its terms and staking transaction,
    /// staked by `staker`'s key.
    async fn owned_delegation(
        &self,
        client: &CosmosClient,
        request: &StakingRequest,
        staker: &Staker,
    ) -> Result<
        (
            BtcDelegation,
            BabylonStakingParams,
            tx::DelegationTerms,
            bitcoin::Transaction,
        ),
        SpectraBridgeError,
    > {
        let txid: Txid = request
            .position_id
            .as_deref()
            .and_then(|id| id.parse().ok())
            .ok_or_else(|| SpectraBridgeError::invalid("Select an owned staking position"))?;
        if request.validator_id.is_some() || request.amount.is_some() {
            return Err(SpectraBridgeError::invalid(
                "An unbonding or withdrawal takes the whole position",
            ));
        }
        let delegation = client
            .fetch_btc_delegation(&txid.to_string())
            .await?
            .ok_or_else(|| SpectraBridgeError::invalid("Babylon holds no such stake"))?;
        if delegation.staker_key != staker.key {
            return Err(SpectraBridgeError::invalid(
                "This stake is not this wallet's",
            ));
        }
        let params = client
            .fetch_babylon_params(delegation.params_version)
            .await?;
        let (terms, staking) = delegation_terms(&delegation, &params, txid)?;
        Ok((delegation, params, terms, staking))
    }

    async fn prepare_babylon_unbond(
        &self,
        request: &StakingRequest,
        staker: Staker,
    ) -> Result<PreparedBabylonUnbond, SpectraBridgeError> {
        let client = self.babylon_client(&[EndpointCapability::Staking]).await?;
        let (delegation, params, terms, staking) =
            self.owned_delegation(&client, request, &staker).await?;
        let holding = self
            .babylon_holding(request.chain_id, &terms, &delegation, &staking)
            .await?;
        if delegation.status != DelegationStatus::Active
            || !matches!(
                holding,
                Holding::Locked {
                    path: WithdrawalPath::Expired,
                    unlocks_at: Some(_),
                    ..
                }
            )
        {
            return Err(SpectraBridgeError::invalid("Only an active stake unbonds"));
        }
        let mut unbond = PreparedBabylonUnbond {
            params,
            staker,
            finality_providers: delegation.finality_providers.clone(),
            staking_time: delegation.staking_time,
            staking_txid: staking.compute_txid().into(),
            staking_index: delegation.staking_output_index,
            staking_value: delegation.total,
            covenant_signatures: Vec::new(),
        };
        let digest = unbond.spend()?.sighash()?;
        unbond.covenant_signatures = crate::staking::babylon::covenant_quorum(
            &unbond.params,
            &delegation.unbonding_signatures,
            digest,
        )
        .ok_or_else(|| {
            SpectraBridgeError::invalid(
                "Babylon's covenant committee has not signed this stake's unbonding yet",
            )
        })?;
        Ok(unbond)
    }

    async fn prepare_babylon_withdraw(
        &self,
        request: &StakingRequest,
        staker: Staker,
    ) -> Result<PreparedBabylonWithdraw, SpectraBridgeError> {
        let chain = request.chain_id;
        let client = self.babylon_client(&[EndpointCapability::Staking]).await?;
        let (delegation, params, terms, staking) =
            self.owned_delegation(&client, request, &staker).await?;
        let Holding::Locked {
            path,
            txid,
            index,
            value,
            unlocks_at: Some(unlocks_at),
        } = self
            .babylon_holding(chain, &terms, &delegation, &staking)
            .await?
        else {
            return Err(SpectraBridgeError::invalid(
                "This stake has nothing to withdraw",
            ));
        };
        let tip = self
            .utxo_client(chain, &[EndpointCapability::Utxo])
            .await?
            .fetch_tip_height()
            .await?;
        if tip + 1 < unlocks_at {
            return Err(SpectraBridgeError::refused(
                "This stake's bitcoin unlocks at block %@.",
                [unlocks_at.to_string().as_str()],
            ));
        }
        let FeePolicy::Rate(fee_rate) = self.account_fee_policy(chain, None).await? else {
            return Err(SpectraBridgeError::failure("Bitcoin pays by fee rate"));
        };
        let destination = bitcoin::ScriptBuf::from_bytes(staker.source.script_pubkey.clone());
        let fee = super::send_stage::litecoin::fee_for_vsize(
            &fee_rate,
            terms.withdrawal_vsize(path, &destination)?,
        )?;
        let withdraw = PreparedBabylonWithdraw {
            params,
            staker,
            finality_providers: delegation.finality_providers.clone(),
            staking_time: delegation.staking_time,
            path,
            txid,
            index,
            value,
            fee,
            fee_rate,
        };
        withdraw.spend()?;
        Ok(withdraw)
    }

    /// Where a delegation's bitcoin stands: the staking output, then the
    /// unbonding output, then either slashing transaction's change, read
    /// from the addresses that hold them.
    async fn babylon_holding(
        &self,
        chain: Chain,
        terms: &tx::DelegationTerms,
        delegation: &BtcDelegation,
        staking: &bitcoin::Transaction,
    ) -> Result<Holding, SpectraBridgeError> {
        let client = self.utxo_client(chain, &[EndpointCapability::Utxo]).await?;
        let scripts = terms.scripts()?;
        let staking_outpoint = bitcoin::OutPoint {
            txid: staking.compute_txid(),
            vout: delegation.staking_output_index,
        };
        let unbonding = terms.unbonding_transaction(staking_outpoint, delegation.total)?;
        let unbonding_outpoint = bitcoin::OutPoint {
            txid: unbonding.compute_txid(),
            vout: 0,
        };
        let slashings = [
            terms.slashing_transaction(staking_outpoint, delegation.total)?,
            terms.slashing_transaction(unbonding_outpoint, unbonding.output[0].value.to_sat())?,
        ];
        let outputs = [
            (
                WithdrawalPath::Expired,
                scripts.staking_output()?.script_pubkey(),
                vec![staking_outpoint],
                terms.keys.staking_time,
            ),
            (
                WithdrawalPath::Unbonded,
                scripts.unbonding_output()?.script_pubkey(),
                vec![unbonding_outpoint],
                terms.keys.unbonding_time,
            ),
            (
                WithdrawalPath::Slashed,
                scripts.slashing_change_output()?.script_pubkey(),
                slashings
                    .iter()
                    .map(|slashing| bitcoin::OutPoint {
                        txid: slashing.compute_txid(),
                        vout: 1,
                    })
                    .collect(),
                terms.keys.unbonding_time,
            ),
        ];
        for (path, script, outpoints, blocks) in outputs {
            if let Some(holding) =
                Self::held_at(&client, &address_of(&script)?, &outpoints, path, blocks).await?
            {
                return Ok(holding);
            }
        }
        Ok(match delegation.status {
            DelegationStatus::Pending | DelegationStatus::Verified => Holding::Unsent,
            DelegationStatus::Active | DelegationStatus::Unbonded | DelegationStatus::Expired => {
                Holding::Gone
            }
        })
    }

    /// The output among `outpoints` the address holds, if any, locked for
    /// `blocks` after it confirms.
    async fn held_at(
        client: &UtxoClient,
        address: &str,
        outpoints: &[bitcoin::OutPoint],
        path: WithdrawalPath,
        blocks: u16,
    ) -> Result<Option<Holding>, SpectraBridgeError> {
        for utxo in client.fetch_utxos(address).await? {
            let Ok(txid) = utxo.txid.parse::<Txid>() else {
                continue;
            };
            if outpoints.contains(&bitcoin::OutPoint {
                txid: txid.into(),
                vout: utxo.vout,
            }) {
                return Ok(Some(Holding::Locked {
                    path,
                    txid,
                    index: utxo.vout,
                    value: utxo.value,
                    unlocks_at: utxo
                        .status
                        .block_height
                        .filter(|_| utxo.status.confirmed)
                        .map(|height| height + u64::from(blocks)),
                }));
            }
        }
        Ok(None)
    }

    /// The staking transactions whose stakes the wallet may hold: `targets`
    /// that are transaction ids (its own reviewed stakes among them) and
    /// its newest outgoing Bitcoin transactions, which find a stake made
    /// before a restore.
    async fn babylon_candidates(
        &self,
        wallet_id: &str,
        chain: Chain,
        targets: &[String],
    ) -> Result<Vec<Txid>, SpectraBridgeError> {
        let mut candidates: Vec<Txid> = targets.iter().filter_map(|t| t.parse().ok()).collect();
        candidates.extend(
            self.fetch_all_history_records()
                .await?
                .into_iter()
                .filter(|record| {
                    record.wallet_id.as_deref() == Some(wallet_id)
                        && record.chain_id == chain
                        && crate::store::wallet_domain::transaction_amount_direction(
                            record.kind,
                            &record.amount,
                        ) == crate::store::wallet_domain::TransactionDirection::Outgoing
                })
                .filter_map(|record| record.transaction_hash?.parse::<Txid>().ok())
                .take(DISCOVERY_LIMIT),
        );
        candidates.sort();
        candidates.dedup();
        Ok(candidates)
    }

    /// The stakes the wallet holds, as Babylon and Bitcoin report them: each
    /// candidate Babylon holds a delegation for whose staker key is the
    /// one `owner` pays.
    pub(super) async fn fetch_babylon_staking_positions(
        &self,
        wallet_id: &str,
        chain: Chain,
        owner: &str,
        targets: &[String],
    ) -> Result<Vec<StakingPosition>, SpectraBridgeError> {
        use futures::StreamExt as _;
        let client = self.babylon_client(&[EndpointCapability::Staking]).await?;
        let owner_script = bitcoin::Address::from_str(owner)
            .map_err(SpectraBridgeError::invalid)?
            .require_network(bitcoin::Network::Bitcoin)
            .map_err(SpectraBridgeError::invalid)?
            .script_pubkey();
        let candidates = self.babylon_candidates(wallet_id, chain, targets).await?;
        let delegations: Vec<(Txid, BtcDelegation)> = futures::stream::iter(candidates)
            .map(|txid| {
                let client = &client;
                async move {
                    Ok::<_, SpectraBridgeError>(
                        client
                            .fetch_btc_delegation(&txid.to_string())
                            .await?
                            .map(|delegation| (txid, delegation)),
                    )
                }
            })
            .buffered(LOOKUPS_IN_FLIGHT)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .filter(|(_, delegation)| {
                crate::staking::babylon::key_pays(&delegation.staker_key, owner_script.as_bytes())
            })
            .collect();
        let mut params: BTreeMap<u32, BabylonStakingParams> = BTreeMap::new();
        let mut positions = Vec::new();
        if delegations.is_empty() {
            return Ok(positions);
        }
        let tip = self
            .utxo_client(chain, &[EndpointCapability::Utxo])
            .await?
            .fetch_tip_height()
            .await?;
        for (txid, delegation) in delegations {
            let version = match params.entry(delegation.params_version) {
                std::collections::btree_map::Entry::Occupied(known) => known.into_mut(),
                std::collections::btree_map::Entry::Vacant(unread) => unread.insert(
                    client
                        .fetch_babylon_params(delegation.params_version)
                        .await?,
                ),
            };
            let (terms, staking) = delegation_terms(&delegation, version, txid)?;
            let holding = self
                .babylon_holding(chain, &terms, &delegation, &staking)
                .await?;
            let (status, value, actions) = match holding {
                Holding::Gone => continue,
                Holding::Unsent => (StakingPositionStatus::Activating, delegation.total, vec![]),
                Holding::Locked {
                    unlocks_at, value, ..
                } if unlocks_at.is_some_and(|height| tip + 1 >= height) => (
                    StakingPositionStatus::Withdrawable,
                    value,
                    vec![StakingAction::Withdraw],
                ),
                Holding::Locked {
                    path: WithdrawalPath::Expired,
                    unlocks_at,
                    value,
                    ..
                } => match delegation.status {
                    DelegationStatus::Active if unlocks_at.is_some() => (
                        StakingPositionStatus::Active,
                        value,
                        vec![StakingAction::Unstake],
                    ),
                    DelegationStatus::Unbonded | DelegationStatus::Expired => {
                        (StakingPositionStatus::Unbonding, value, vec![])
                    }
                    _ => (StakingPositionStatus::Activating, value, vec![]),
                },
                Holding::Locked { value, .. } => (StakingPositionStatus::Unbonding, value, vec![]),
            };
            let units = |shown: bool| if shown { value.to_string() } else { "0".into() };
            positions.push(StakingPosition {
                id: txid.to_string(),
                owner: owner.to_string(),
                validator_identifier: delegation
                    .finality_providers
                    .first()
                    .map(hex::encode)
                    .unwrap_or_default(),
                vote_delegate_identifier: None,
                staked_amount_smallest_unit: units(matches!(
                    status,
                    StakingPositionStatus::Active | StakingPositionStatus::Activating
                )),
                unbonding_amount_smallest_unit: units(status == StakingPositionStatus::Unbonding),
                withdrawable_amount_smallest_unit: units(
                    status == StakingPositionStatus::Withdrawable,
                ),
                status,
                claimable_rewards_smallest_unit: None,
                pending_rewards_smallest_unit: None,
                rewards_unlock_time_unix: None,
                unlock_epoch: None,
                unlock_time_unix: None,
                available_actions: actions,
            });
        }
        Ok(positions)
    }

    /// Sign a reviewed stake, unbonding or withdrawal. A stake signs both
    /// its staking transaction, with the wallet's keys, and its
    /// registration, with the registering wallet's key opened by
    /// `registration_password`.
    pub(super) async fn sign_babylon_staking(
        &self,
        stored: &StoredSend,
        signer: &super::send_identity::ResolvedSendIdentity,
        registration_password: Option<&str>,
    ) -> Result<PreparedSubmission, SpectraBridgeError> {
        let chain = stored.view.chain_id;
        let PreparedPayload::Babylon(prepared) = &stored.prepared else {
            return Err(SpectraBridgeError::invalid("Not a Bitcoin stake"));
        };
        let (staker, secret) = Self::babylon_staker(&stored.view.sender, signer)?;
        let changed = || SpectraBridgeError::failure("Signer changed; build and review again");
        let (payload, txid) = match prepared {
            PreparedBabylon::Stake(stake) => {
                stake.validate()?;
                if staker != stake.staker {
                    return Err(changed());
                }
                let keys = self
                    .unspent_input_keys(chain, &stake.inputs, signer, &Default::default())
                    .await?;
                let unsigned = stake.staking_transaction()?;
                let outputs: Vec<(Vec<u8>, u64)> = unsigned
                    .output
                    .iter()
                    .map(|output| (output.script_pubkey.to_bytes(), output.value.to_sat()))
                    .collect();
                let signed = crate::send::bitcoin::sign_inputs(
                    &stake
                        .inputs
                        .iter()
                        .zip(&keys)
                        .map(|(input, key)| crate::send::bitcoin::SigningInput {
                            utxo: &input.utxo,
                            private_key: key,
                        })
                        .collect::<Vec<_>>(),
                    &outputs,
                    unsigned.version,
                    bitcoin::Sequence::MAX,
                )?;
                let txid = crate::send::payload::bitcoin_transaction_id(&hex::encode(&signed));
                if txid != Some(unsigned.compute_txid().to_string()) {
                    return Err(SpectraBridgeError::failure(
                        "The signed staking transaction is not the registered one",
                    ));
                }
                let message = stake.registration_message(&secret)?;
                let (wallet, sender) = self
                    .registration_wallet(&stake.registration.wallet_id)
                    .await?;
                if sender != stake.registration.sender {
                    return Err(changed());
                }
                let identity = self
                    .resolve_send_identity(Chain::Babylon, &wallet.id, registration_password)
                    .await?;
                if identity.from_address != stake.registration.sender {
                    return Err(changed());
                }
                let key = SecretKey::from_slice(&identity.private_key()?)
                    .map_err(SpectraBridgeError::invalid)?;
                let (raw, _) = stake
                    .registration_transaction(message)?
                    .sign(Chain::Babylon, &key)?;
                use base64::Engine as _;
                (
                    SignedPayload::BabylonStake {
                        staking_tx: hex::encode(signed),
                        registration: base64::engine::general_purpose::STANDARD.encode(raw),
                    },
                    unsigned.compute_txid(),
                )
            }
            PreparedBabylon::Unbond(unbond) => {
                if staker != unbond.staker {
                    return Err(changed());
                }
                let terms = unbond.terms()?;
                let spend = unbond.spend()?;
                let staker_signature = tx::sign(&secret, spend.sighash()?);
                let stack = terms.unbonding_stack(
                    staker_signature,
                    &unbond
                        .covenant_signatures
                        .iter()
                        .map(|signature| (signature.key, signature.signature))
                        .collect::<Vec<_>>(),
                )?;
                let signed = spend.witnessed(stack);
                (
                    SignedPayload::Hex(bitcoin::consensus::encode::serialize_hex(&signed)),
                    signed.compute_txid(),
                )
            }
            PreparedBabylon::Withdraw(withdraw) => {
                if staker != withdraw.staker {
                    return Err(changed());
                }
                let spend = withdraw.spend()?;
                let signed = spend.witnessed(vec![tx::sign(&secret, spend.sighash()?).to_vec()]);
                (
                    SignedPayload::Hex(bitcoin::consensus::encode::serialize_hex(&signed)),
                    signed.compute_txid(),
                )
            }
        };
        Ok(PreparedSubmission {
            payload,
            transaction_hash: Some(txid.to_string()),
            nonce: None,
        })
    }

    /// A reviewed action still stands. Before a stake is signed: the same
    /// parameters, an active finality provider, and the registering account
    /// at the reviewed sequence with its fee. Once it is signed, the
    /// broadcast waits on Babylon: a stake Babylon does not hold yet is
    /// registered here and refused until the committee signs. An unbonding
    /// needs its stake active and unspent, a withdrawal its output unspent
    /// and unlocked.
    pub(super) async fn validate_babylon_staking_state(
        &self,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        let chain = stored.view.chain_id;
        let PreparedPayload::Babylon(prepared) = &stored.prepared else {
            return Err(SpectraBridgeError::invalid("Not a Bitcoin stake"));
        };
        let client = self.babylon_client(&[EndpointCapability::Staking]).await?;
        match prepared {
            PreparedBabylon::Stake(stake) => match &stored.submission {
                None => self.validate_babylon_stake(&client, stake).await,
                Some(submission) => self.registered_stake(&client, stake, submission).await,
            },
            PreparedBabylon::Unbond(unbond) => {
                let txid = unbond.staking_txid;
                let delegation = client
                    .fetch_btc_delegation(&txid.to_string())
                    .await?
                    .ok_or_else(|| {
                        SpectraBridgeError::failure("Babylon no longer holds this stake")
                    })?;
                let (terms, staking) = delegation_terms(&delegation, &unbond.params, txid)?;
                let holding = self
                    .babylon_holding(chain, &terms, &delegation, &staking)
                    .await?;
                if delegation.status != DelegationStatus::Active
                    || !matches!(
                        holding,
                        Holding::Locked {
                            path: WithdrawalPath::Expired,
                            ..
                        }
                    )
                {
                    return Err(SpectraBridgeError::failure(
                        "The stake is no longer active; inspect it again",
                    ));
                }
                Ok(())
            }
            PreparedBabylon::Withdraw(withdraw) => {
                let utxos = self.utxo_client(chain, &[EndpointCapability::Utxo]).await?;
                let spend = withdraw.spend()?;
                let held = Self::held_at(
                    &utxos,
                    &address_of(&spend.prevout.script_pubkey)?,
                    &[spend.transaction.input[0].previous_output],
                    withdraw.path,
                    u16::try_from(spend.transaction.input[0].sequence.0)
                        .map_err(SpectraBridgeError::invalid)?,
                )
                .await?;
                let tip = utxos.fetch_tip_height().await?;
                match held {
                    Some(Holding::Locked {
                        unlocks_at: Some(height),
                        ..
                    }) if tip + 1 >= height => Ok(()),
                    _ => Err(SpectraBridgeError::failure(
                        "The stake's bitcoin is spent or still locked; inspect it again",
                    )),
                }
            }
        }
    }

    async fn validate_babylon_stake(
        &self,
        client: &CosmosClient,
        stake: &PreparedBabylonStake,
    ) -> Result<(), SpectraBridgeError> {
        stake.validate()?;
        if self.current_babylon_params(client).await? != stake.params {
            return Err(SpectraBridgeError::failure(
                "Babylon's staking parameters changed; build and review again",
            ));
        }
        self.check_finality_provider(client, &stake.finality_provider)
            .await?;
        let fees = self
            .babylon_client(&[EndpointCapability::Fee, EndpointCapability::Balance])
            .await?;
        let account = existing_account(&fees, Chain::Babylon, &stake.registration.sender).await?;
        if account.account_number != stake.registration.account_number
            || account.sequence != stake.registration.sequence
        {
            return Err(SpectraBridgeError::failure(
                "The Babylon Genesis wallet sent another transaction; build and review again",
            ));
        }
        if fees
            .fetch_spendable(Chain::Babylon, &stake.registration.sender)
            .await?
            < stake.registration.fee
        {
            return Err(SpectraBridgeError::failure(
                "The Babylon Genesis wallet no longer holds the registration's fee",
            ));
        }
        Ok(())
    }

    /// Whether a signed stake's staking transaction may go to Bitcoin:
    /// Babylon holds it and its committee has signed. One Babylon does not
    /// hold is registered now, and refused until the committee signs.
    async fn registered_stake(
        &self,
        client: &CosmosClient,
        stake: &PreparedBabylonStake,
        submission: &PreparedSubmission,
    ) -> Result<(), SpectraBridgeError> {
        let SignedPayload::BabylonStake { registration, .. } = &submission.payload else {
            return Err(SpectraBridgeError::failure(
                "A stake signs its registration",
            ));
        };
        let txid = stake.staking_txid()?.to_string();
        match client.fetch_btc_delegation(&txid).await? {
            None => {
                let fees = self
                    .babylon_client(&[EndpointCapability::Fee, EndpointCapability::Balance])
                    .await?;
                let account =
                    existing_account(&fees, Chain::Babylon, &stake.registration.sender).await?;
                if account.sequence != stake.registration.sequence {
                    return Err(SpectraBridgeError::failed(
                        "The stake's registration can no longer reach Babylon Genesis: its wallet sent another transaction first.",
                        Vec::<&str>::new(),
                    ));
                }
                CosmosClient::new(
                    self.endpoints_for(Chain::Babylon, &[EndpointCapability::Broadcast])
                        .await?,
                )
                .broadcast(registration)
                .await?;
                Err(SpectraBridgeError::refused(
                    "Babylon Genesis took the stake's registration. Broadcast again once its covenant committee has signed, usually within minutes.",
                    Vec::<&str>::new(),
                ))
            }
            Some(delegation)
                if delegation.staking_tx
                    != bitcoin::consensus::encode::serialize(&stake.staking_transaction()?) =>
            {
                Err(SpectraBridgeError::failure(
                    "Babylon holds another transaction under this stake's id",
                ))
            }
            Some(delegation) if delegation.status == DelegationStatus::Pending => {
                Err(SpectraBridgeError::refused(
                    "Babylon Genesis's covenant committee has not signed the stake yet. Broadcast again in a few minutes.",
                    Vec::<&str>::new(),
                ))
            }
            Some(_) => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "tests/staking_babylon.rs"]
mod tests;
