//! Tezos: building, revalidating, signing and expiring a transfer of tez,
//! and its send preview.
//!
//! A transfer's gas and storage come from a node's simulation of it. An
//! account whose key is not on chain cannot be simulated until its reveal
//! names that key, which only signing has: its first transfer is limited by
//! the protocol's own costs for a reveal and for a transfer to an implicit
//! account, and is simulated with its key just before it is signed.
use super::protocols::{StagedAmount, protocol_u64};
use super::*;
use crate::api::tezos_rpc::{
    TezosAccount, TezosBlock, TezosClient, TezosConsumption, TezosContent,
};
use crate::derivation::tezos::decode_address;
use crate::registry::{TezosNetwork, TezosProtocol};
use crate::send::payload::SignedPayload;
use crate::send::preview_types::SendPreview;
use crate::send::tezos::{PreparedTezosTransfer, TezosTransferTerms};

/// The storage an operation that consumed `used` needs: the origination size
/// of every account or contract it creates, exactly, and what the contracts
/// it calls add to their storage, with headroom.
fn storage_needed(
    network: &TezosNetwork,
    protocol: &TezosProtocol,
    used: &TezosConsumption,
) -> Option<u64> {
    let created = used.allocations.checked_mul(protocol.origination_size)?;
    let paid = match used.paid_storage {
        0 => 0,
        paid => paid.checked_add(network.storage_headroom)?,
    };
    created.checked_add(paid)
}

/// What a node says a transfer needs before it is built: the protocol it is
/// forged for, its branch, the sender's account and the limits each of its
/// operations takes.
struct TezosPlan {
    protocol: &'static TezosProtocol,
    branch: TezosBlock,
    account: TezosAccount,
    reveal_gas_limit: Option<u64>,
    gas_limit: u64,
    storage_limit: u64,
}

/// The protocol a verified node runs, refused when `registry` does not
/// list it or the next block will run another.
async fn current_protocol(
    client: &TezosClient,
    network: &TezosNetwork,
) -> Result<&'static TezosProtocol, SpectraBridgeError> {
    let (protocol, next) = client.fetch_protocols().await?;
    match network.protocol(&protocol) {
        Some(known) if next == protocol => Ok(known),
        _ => Err(SpectraBridgeError::refused(
            "Tezos runs protocol %@, whose operations Spectra does not yet sign.",
            [if next == protocol { protocol } else { next }],
        )),
    }
}

/// Plan a transfer of `amount` mutez from `sender` to `destination` on a
/// verified node.
async fn plan_transfer(
    client: &TezosClient,
    chain: Chain,
    sender: &str,
    destination: &str,
    amount: u64,
) -> Result<TezosPlan, SpectraBridgeError> {
    let network = chain.tezos_network()?;
    let protocol = current_protocol(client, network).await?;
    let branch = client.fetch_block(network.branch_depth).await?;
    let account = client.fetch_account(sender).await?;
    let mut plan = TezosPlan {
        protocol,
        branch,
        account,
        reveal_gas_limit: None,
        gas_limit: 0,
        storage_limit: 0,
    };
    plan.limit(client, chain, sender, destination, amount)
        .await?;
    Ok(plan)
}

impl TezosPlan {
    /// Set the limits a transfer of `amount` mutez from `sender` to
    /// `destination` takes from this plan's branch and account.
    async fn limit(
        &mut self,
        client: &TezosClient,
        chain: Chain,
        sender: &str,
        destination: &str,
        amount: u64,
    ) -> Result<(), SpectraBridgeError> {
        let network = chain.tezos_network()?;
        let protocol = self.protocol;
        let counter = self
            .account
            .counter
            .checked_add(1)
            .ok_or_else(|| SpectraBridgeError::failure("Tezos counter overflows"))?;
        let headroom = |gas: u64| {
            gas.checked_add(network.gas_headroom)
                .ok_or_else(|| SpectraBridgeError::failure("Tezos gas overflows"))
        };
        if self.account.revealed {
            if self.account.balance < u128::from(amount) {
                return Err(SpectraBridgeError::failed(
                    "Insufficient %@ for the amount plus the network fee.",
                    [chain.coin_symbol()],
                ));
            }
            let simulated = client
                .simulate(
                    network.chain_id,
                    &self.branch.hash,
                    &[TezosContent::Transaction {
                        source: sender.to_string(),
                        fee: 0,
                        counter,
                        gas_limit: protocol.hard_gas_limit_per_operation,
                        storage_limit: protocol.hard_storage_limit_per_operation,
                        amount,
                        destination: destination.to_string(),
                    }],
                )
                .await?;
            let used = simulated
                .first()
                .ok_or_else(|| SpectraBridgeError::failure("Tezos simulation answered nothing"))?;
            self.reveal_gas_limit = None;
            self.gas_limit = headroom(used.gas())?;
            self.storage_limit = storage_needed(network, protocol, used)
                .ok_or_else(|| SpectraBridgeError::failure("Tezos storage overflows"))?;
            return Ok(());
        }
        // The reveal names the key, which only signing has: no node can
        // simulate the batch yet. A transfer to an implicit account costs the
        // protocol's fixed gas and, when that account is empty, its creation;
        // a contract's code could cost anything.
        if !decode_address(destination)?.is_implicit() {
            return Err(SpectraBridgeError::refused(
                "%@ has not revealed its key yet, which its first transfer does. Send that one to a tz address; a contract can be paid after.",
                [sender],
            ));
        }
        let empty = client.fetch_account(destination).await?.balance == 0;
        self.reveal_gas_limit = Some(headroom(protocol.reveal_gas)?);
        self.gas_limit = headroom(protocol.implicit_transfer_gas)?;
        self.storage_limit = if empty { protocol.origination_size } else { 0 };
        Ok(())
    }
}

/// The transfer `plan` describes.
fn prepared_from(
    chain: Chain,
    plan: &TezosPlan,
    sender: &str,
    destination: &str,
    amount: u128,
) -> Result<PreparedTezosTransfer, SpectraBridgeError> {
    Ok(crate::send::tezos::prepare_transfer(
        chain,
        TezosTransferTerms {
            source: sender,
            destination,
            amount,
            protocol: plan.protocol.hash,
            branch: &plan.branch.hash,
            branch_level: plan.branch.level,
            counter: plan.account.counter,
            reveal_gas_limit: plan.reveal_gas_limit,
            gas_limit: plan.gas_limit,
            storage_limit: plan.storage_limit,
        },
    )?)
}

/// What the batch costs the sender beyond the amount: its fees and the most
/// it burns for storage. This is the fee a Tezos send reviews.
fn network_cost(
    chain: Chain,
    prepared: &PreparedTezosTransfer,
) -> Result<u128, SpectraBridgeError> {
    prepared
        .total_fee()
        .checked_add(prepared.max_burn(chain)?)
        .ok_or_else(|| SpectraBridgeError::failure("Tezos fee overflows"))
}

impl WalletService {
    async fn tezos_client(
        &self,
        chain: Chain,
        needs: &[EndpointCapability],
    ) -> Result<TezosClient, SpectraBridgeError> {
        Ok(TezosClient::new(self.endpoints_for(chain, needs).await?))
    }

    pub(super) async fn prepare_tezos(
        &self,
        chain: Chain,
        request: &mut crate::send::SendExecutionRequest,
        sender: &str,
        staged: StagedAmount,
    ) -> Result<PreparedPayload, SpectraBridgeError> {
        if request.contract_address.is_some() {
            return Err(SpectraBridgeError::failure(
                "Tezos sends carry tez only; FA1.2 and FA2 tokens are not sent",
            ));
        }
        let amount = protocol_u64(staged.amount)?;
        let client = self
            .tezos_client(
                chain,
                &[
                    EndpointCapability::Verification,
                    EndpointCapability::Balance,
                    EndpointCapability::Fee,
                ],
            )
            .await?;
        let decimals = u32::from(chain.native_decimals());
        let symbol = chain.coin_symbol();
        let plan = plan_transfer(&client, chain, sender, &request.to_address, amount).await?;
        let prepared = prepared_from(chain, &plan, sender, &request.to_address, staged.amount)?;
        let required = prepared.most_debited(chain)?;
        if plan.account.balance < required {
            let required = crate::amount::decimal::from_units(required, decimals);
            return Err(SpectraBridgeError::failed(
                "Insufficient %@ for the amount plus the network fee (requires %@ %@).",
                [symbol, required.as_str(), symbol],
            ));
        }
        request.fee_amount = Some(crate::amount::decimal::from_units(
            network_cost(chain, &prepared)?,
            decimals,
        ));
        Ok(PreparedPayload::Tezos(prepared))
    }

    /// Recheck a prepared transfer against the chain before it is signed:
    /// the same network and protocol, its branch still live, the sender's
    /// counter and key where the batch left them, and the tez to pay for
    /// it all.
    pub(super) async fn validate_tezos_state(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        let PreparedPayload::Tezos(prepared) = &stored.prepared else {
            return Ok(());
        };
        prepared.validate(chain)?;
        let client = self
            .tezos_client(
                chain,
                &[
                    EndpointCapability::Verification,
                    EndpointCapability::Balance,
                ],
            )
            .await?;
        let protocol = current_protocol(&client, chain.tezos_network()?).await?;
        if protocol.hash != prepared.protocol {
            return Err(SpectraBridgeError::failure(
                "Tezos changed protocol; build and review again",
            ));
        }
        if client.fetch_head_level().await? >= prepared.expires_at_level {
            return Err(SpectraBridgeError::failure(
                "Tezos operation expired; build and review again",
            ));
        }
        let account = client.fetch_account(&prepared.source).await?;
        let first = prepared
            .reveal
            .map_or(prepared.transaction.counter, |reveal| reveal.counter);
        if account.counter.checked_add(1) != Some(first)
            || account.revealed != prepared.reveal.is_none()
        {
            return Err(SpectraBridgeError::failure(
                "Tezos account counter changed; build and review again",
            ));
        }
        if account.balance < prepared.most_debited(chain)? {
            return Err(SpectraBridgeError::failed(
                "Insufficient %@ for the amount plus the network fee.",
                [chain.coin_symbol()],
            ));
        }
        Ok(())
    }

    /// Simulate the exact batch, its reveal naming the signing key, and sign
    /// it only when every operation fits the limits it was reviewed with.
    pub(super) async fn sign_staged_tezos(
        &self,
        chain: Chain,
        stored: &StoredSend,
        signer: &crate::service::send_identity::ResolvedSendIdentity,
    ) -> Result<(SignedPayload, Option<String>), SpectraBridgeError> {
        let PreparedPayload::Tezos(prepared) = &stored.prepared else {
            return Err(SpectraBridgeError::failure("Not a Tezos transaction"));
        };
        let protocol = prepared.validate(chain)?;
        let key = crate::send::keys::Ed25519Seed::from_hex(&signer.private_key_hex)?;
        let client = self
            .tezos_client(
                chain,
                &[EndpointCapability::Verification, EndpointCapability::Fee],
            )
            .await?;
        let network = chain.tezos_network()?;
        let used = client
            .simulate(
                network.chain_id,
                &prepared.branch,
                &prepared.contents(&key.public_key()),
            )
            .await?;
        let limits = prepared
            .reveal
            .iter()
            .chain(std::iter::once(&prepared.transaction));
        for (used, limits) in used.iter().zip(limits) {
            let storage = storage_needed(network, protocol, used)
                .ok_or_else(|| SpectraBridgeError::failure("Tezos storage overflows"))?;
            if used.gas() > limits.gas_limit || storage > limits.storage_limit {
                return Err(SpectraBridgeError::failure(
                    "Tezos operation needs more gas or storage than reviewed; build and review again",
                ));
            }
        }
        let (signed, hash) = prepared.sign(chain, &key)?;
        Ok((SignedPayload::Hex(hex::encode(signed)), Some(hash)))
    }

    /// Whether a signed Tezos operation can no longer be included: the
    /// chain has reached the level its branch expires at.
    pub(super) async fn tezos_signature_expired(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<bool, SpectraBridgeError> {
        let PreparedPayload::Tezos(prepared) = &stored.prepared else {
            return Ok(false);
        };
        let client = self
            .tezos_client(chain, &[EndpointCapability::Verification])
            .await?;
        Ok(client.fetch_head_level().await? >= prepared.expires_at_level)
    }

    /// A Tezos send's quote: what the transfer of the most `address` can
    /// send to `destination` costs beyond its amount — its fees and the most
    /// it burns — and what is left to send after it. The amount's Zarith
    /// encoding, and with it the fee and the simulated gas, grows with the
    /// amount, so the transfer priced is the one of what is left after the
    /// cheapest. With no recipient named, the transfer to `address` itself
    /// prices the gas and creating an empty recipient the storage: the most
    /// a transfer to a tz address costs, which one to a contract can exceed.
    /// A contract is priced once named, and the fee basis says which.
    pub(in crate::service) async fn preview_tezos_send(
        &self,
        chain: Chain,
        address: &str,
        destination: Option<&str>,
    ) -> Result<SendPreview, SpectraBridgeError> {
        let client = self
            .tezos_client(
                chain,
                &[
                    EndpointCapability::Fee,
                    EndpointCapability::Balance,
                    EndpointCapability::Verification,
                ],
            )
            .await?;
        let named = destination.filter(|d| !d.trim().is_empty());
        let destination = named.unwrap_or(address);
        let cost_of = |plan: &mut TezosPlan, amount: u128| {
            if named.is_none() {
                plan.storage_limit = plan.storage_limit.max(plan.protocol.origination_size);
            }
            network_cost(
                chain,
                &prepared_from(chain, plan, address, destination, amount)?,
            )
        };
        let mut plan = plan_transfer(&client, chain, address, destination, 1).await?;
        let balance = plan.account.balance;
        let least = cost_of(&mut plan, 1)?;
        let cost = match balance.saturating_sub(least) {
            0 => least,
            most => {
                plan.limit(&client, chain, address, destination, protocol_u64(most)?)
                    .await?;
                // At least the cheapest transfer's cost, so the maximum is
                // never more than the amount just priced.
                cost_of(&mut plan, most)?.max(least)
            }
        };
        let units = |amount: u128| {
            crate::amount::decimal::from_units(amount, u32::from(chain.native_decimals()))
        };
        Ok(SendPreview {
            estimated_network_fee: units(cost),
            spendable_balance: units(balance),
            max_sendable: units(balance.saturating_sub(cost)),
            // A contract's code could cost anything, so the quote with none
            // named holds for a tz address only, and the build prices the
            // recipient itself.
            fee_basis: Some(match named {
                Some(_) => crate::error::LocalizableMessage::sentence(
                    "Gas and storage burn of this transfer at the network's minimal fee",
                ),
                None => crate::error::LocalizableMessage::sentence(
                    "Gas at the network's minimal fee, and the storage burn of creating an empty tz recipient; a contract is priced once entered",
                ),
            }),
            ..Default::default()
        })
    }
}

#[cfg(test)]
#[path = "../tests/send_stage_tezos.rs"]
mod tests;
