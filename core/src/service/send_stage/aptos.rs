//! Aptos: building, revalidating, signing and expiring its staged
//! transactions, and a transfer's send preview.
use super::protocols::{StagedAmount, protocol_u64};
use super::*;
use crate::api::aptos_rest::AptosSimulation;
use crate::send::aptos::PreparedAptosTransfer;
use crate::send::payload::SignedPayload;
use crate::send::preview_types::SendPreview;

/// APT as `coin::transfer` names it.
const APT: &str = "0x1::aptos_coin::AptosCoin";

/// The most gas a transfer is signed for, in gas units. At the network's
/// minimum price of 100 octas a unit, a transfer to an address holding none
/// of the asset uses about 5,500, nearly all of it the storage fee for the
/// recipient's new store, and a sender's first transaction about 5,000 more
/// for its account; storage fees are set in octas, so they take fewer units
/// at a higher price. A transfer's measuring simulation carries this
/// maximum.
const MAX_TRANSFER_GAS: u64 = 20_000;

/// The most a gas unit may cost, in octas: a hundred times the network's
/// minimum (`min_price_per_gas_unit`, 100), which its estimate answers
/// while blocks are not full. One node's estimate above it is refused
/// rather than signed.
const MAX_GAS_UNIT_PRICE: u64 = 10_000;

/// The node's gas unit price, refused when zero or above
/// [`MAX_GAS_UNIT_PRICE`].
async fn gas_unit_price(client: &AptosClient) -> Result<u64, SpectraBridgeError> {
    let price = client.fetch_gas_price().await?;
    if price == 0 {
        return Err(SpectraBridgeError::invalid("Invalid fee"));
    }
    if price > MAX_GAS_UNIT_PRICE {
        return Err(SpectraBridgeError::failed(
            "Aptos asks a gas unit price of %@ octas, above the %@ octas Spectra pays at most.",
            [price, MAX_GAS_UNIT_PRICE],
        ));
    }
    Ok(price)
}

/// The gas a transfer whose simulation used `used` is signed for: half as
/// much again, as the Aptos CLI signs (`adjust_gas_headroom`), since the
/// state a transfer reads and writes can change before it lands, and never
/// more than [`MAX_TRANSFER_GAS`].
fn signed_gas(used: u64) -> u64 {
    (used.saturating_mul(3) / 2).min(MAX_TRANSFER_GAS)
}

/// The gas `simulation` used, refused with the node's reason when it did
/// not execute.
fn executed(simulation: AptosSimulation) -> Result<u64, SpectraBridgeError> {
    if !simulation.success {
        return Err(SpectraBridgeError::failed(
            "The node's simulation of this transfer failed: %@",
            [simulation.vm_status],
        ));
    }
    Ok(simulation.gas_used)
}

/// The gas `transfer` is signed for, from a simulation of it whose gas
/// nobody pays: what the sender holds does not limit what is measured, and
/// a transfer the sender cannot pay for is refused for its funds after.
/// `transfer` carries [`MAX_TRANSFER_GAS`].
async fn measured_gas(
    client: &AptosClient,
    transfer: &PreparedAptosTransfer,
) -> Result<u64, SpectraBridgeError> {
    let simulation = client
        .simulate(&transfer.sponsored_simulation()?, transfer.max_gas)
        .await?;
    Ok(signed_gas(executed(simulation)?))
}

/// Refuse `transfer` unless a node's simulation of it as it is signed,
/// paying its own gas, executes.
async fn require_simulated(
    client: &AptosClient,
    transfer: &PreparedAptosTransfer,
) -> Result<(), SpectraBridgeError> {
    let simulation = client
        .simulate(&transfer.unsigned_simulation()?, transfer.max_gas)
        .await?;
    executed(simulation).map(|_| ())
}

impl WalletService {
    /// Recheck a prepared Aptos transaction against the chain: its network,
    /// sequence number and expiration, the balances that pay it, and a
    /// node's simulation of it as it is signed.
    pub(super) async fn validate_aptos_state(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        let now = crate::store::now_unix() as u64;
        let PreparedPayload::Aptos(prepared) = &stored.prepared else {
            return Ok(());
        };
        let client = AptosClient::new(
            self.endpoints_for(
                chain,
                &[
                    EndpointCapability::Verification,
                    EndpointCapability::Balance,
                ],
            )
            .await?,
        );
        if prepared.chain_id() != Some(chain.aptos_chain_id()?) {
            return Err(SpectraBridgeError::failure(
                "Aptos endpoint or prepared transaction is on the wrong network",
            ));
        }
        let (sequence, expiry) = (prepared.sequence, prepared.expiration);
        if sequence != client.fetch_account_info(&stored.view.sender).await?.0 || expiry <= now {
            return Err(SpectraBridgeError::failure(
                "Aptos sequence or expiration is stale; build and review again",
            ));
        }
        let decimals = stored
            .request
            .token_decimals
            .unwrap_or(u32::from(chain.native_decimals()));
        let amount = crate::amount::input::parse_raw_amount(&stored.request.amount_str, decimals)?;
        let native_amount = if let Some(contract) = &stored.request.contract_address {
            if u32::from(
                self.token_decimals(chain, contract, MetadataRead::Fresh)
                    .await?,
            ) != decimals
            {
                return Err(SpectraBridgeError::failure(
                    "Aptos token precision changed; review again",
                ));
            }
            if u128::from(
                client
                    .fetch_token_balance(&stored.view.sender, contract)
                    .await?,
            ) < amount
            {
                return Err(SpectraBridgeError::failure(
                    "Insufficient Aptos token balance",
                ));
            }
            0
        } else {
            amount
        };
        let budget = u128::from(prepared.max_gas)
            .checked_mul(u128::from(prepared.gas_price))
            .and_then(|fee| fee.checked_add(native_amount))
            .ok_or_else(|| SpectraBridgeError::invalid("Aptos gas budget overflow"))?;
        if u128::from(client.fetch_balance(&stored.view.sender).await?.octas) < budget {
            return Err(SpectraBridgeError::failure(
                "Insufficient APT for the reviewed gas budget",
            ));
        }
        require_simulated(&client, prepared).await
    }

    /// Build a transfer for review: its gas measured by simulating it, half
    /// as much again signed for at the node's gas unit price, the amount
    /// and that budget held to what the sender has, and the transfer as it
    /// is signed simulated again.
    pub(super) async fn prepare_aptos(
        &self,
        chain: Chain,
        request: &mut crate::send::SendExecutionRequest,
        sender: &str,
        staged: StagedAmount,
    ) -> Result<PreparedPayload, SpectraBridgeError> {
        if chain.mainnet_counterpart() != Chain::Aptos {
            return Err(SpectraBridgeError::failure("Not a Aptos network"));
        }
        let StagedAmount { eps, amount, .. } = staged;
        let amount = protocol_u64(amount)?;
        let price = gas_unit_price(&AptosClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Fee])
                .await?,
        ))
        .await?;
        let client = AptosClient::new(eps);
        let sequence = client.fetch_account_info(sender).await?.0;
        let expiration =
            crate::store::now_unix() as u64 + chain.aptos_transaction_lifetime_secs()?;
        let network = chain.aptos_chain_id()?;
        let token = request.contract_address.as_deref();
        if let Some(contract) = token
            && client.fetch_token_balance(sender, contract).await? < amount
        {
            return Err(SpectraBridgeError::failure(
                "Insufficient Aptos token balance",
            ));
        }
        let transfer = |max_gas| {
            crate::send::aptos::prepare_token_transfer(
                sender,
                &request.to_address,
                amount,
                sequence,
                price,
                max_gas,
                expiration,
                network,
                token.unwrap_or(APT),
            )
        };
        let gas = measured_gas(&client, &transfer(MAX_TRANSFER_GAS)?).await?;
        let budget = u128::from(gas) * u128::from(price);
        let balance = AptosClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Balance])
                .await?,
        )
        .fetch_balance(sender)
        .await?
        .octas;
        let required = token.map_or(u128::from(amount), |_| 0) + budget;
        if u128::from(balance) < required {
            let required =
                crate::amount::decimal::from_units(required, u32::from(chain.native_decimals()));
            let symbol = chain.coin_symbol();
            return Err(SpectraBridgeError::failed(
                "Insufficient %@ for the amount plus the network fee (requires %@ %@).",
                [symbol, required.as_str(), symbol],
            ));
        }
        let prepared = transfer(gas)?;
        require_simulated(&client, &prepared).await?;
        request.fee_amount = Some(crate::amount::decimal::from_units(
            budget,
            u32::from(chain.native_decimals()),
        ));
        Ok(PreparedPayload::Aptos(prepared))
    }

    /// An APT send's quote: the gas budget the costliest transfer is signed
    /// for, at the node's gas unit price, and the balance less it as the
    /// maximum. The costliest transfer moves the whole balance to an address
    /// holding no APT, whose store it opens; an empty account's quote is
    /// the most any transfer is signed for.
    pub(in crate::service) async fn preview_aptos_send(
        &self,
        chain: Chain,
        address: &str,
    ) -> Result<SendPreview, SpectraBridgeError> {
        let price = gas_unit_price(&AptosClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Fee])
                .await?,
        ))
        .await?;
        let balance = AptosClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Balance])
                .await?,
        )
        .fetch_balance(address)
        .await?
        .octas;
        let gas = if balance == 0 {
            MAX_TRANSFER_GAS
        } else {
            let client = AptosClient::new(
                self.endpoints_for(chain, &[EndpointCapability::Verification])
                    .await?,
            );
            let recipient = format!("0x{}", hex::encode(rand::random::<[u8; 32]>()));
            let costliest = crate::send::aptos::prepare_token_transfer(
                address,
                &recipient,
                balance,
                client.fetch_account_info(address).await?.0,
                price,
                MAX_TRANSFER_GAS,
                crate::store::now_unix() as u64 + chain.aptos_transaction_lifetime_secs()?,
                chain.aptos_chain_id()?,
                APT,
            )?;
            measured_gas(&client, &costliest).await?
        };
        let fee = u128::from(gas) * u128::from(price);
        let units = |value: u128| {
            crate::amount::decimal::from_units(value, u32::from(chain.native_decimals()))
        };
        Ok(SendPreview {
            estimated_network_fee: units(fee),
            spendable_balance: units(u128::from(balance)),
            max_sendable: units(u128::from(balance).saturating_sub(fee)),
            fee_basis: Some(crate::error::LocalizableMessage::new(
                "%@ octas/unit",
                [price],
            )),
            ..Default::default()
        })
    }

    pub(super) async fn sign_staged_aptos(
        &self,
        stored: &StoredSend,
        signer: &crate::service::send_identity::ResolvedSendIdentity,
    ) -> Result<(SignedPayload, Option<String>), SpectraBridgeError> {
        let seed = || crate::send::keys::Ed25519Seed::from_hex(&signer.private_key_hex);
        Ok(match &stored.prepared {
            PreparedPayload::Aptos(p) => {
                let (signed, hash) = p.clone().sign(&seed()?)?;
                (SignedPayload::Hex(hex::encode(signed)), Some(hash))
            }
            _ => {
                return Err(SpectraBridgeError::failure("Not a Aptos transaction"));
            }
        })
    }

    /// Whether a signed Aptos transaction can no longer land.
    pub(super) async fn aptos_signature_expired(
        &self,
        stored: &StoredSend,
    ) -> Result<bool, SpectraBridgeError> {
        let now = crate::store::now_unix();
        Ok(match &stored.prepared {
            PreparedPayload::Aptos(p) => now >= p.expiration as f64,
            _ => false,
        })
    }
}

#[cfg(test)]
#[path = "../tests/send_stage_aptos.rs"]
mod tests;
