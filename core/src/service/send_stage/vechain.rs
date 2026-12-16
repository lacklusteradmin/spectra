//! VeChainThor: building, revalidating, signing and expiring a transfer of
//! VET or of a VIP-180 token, and its send preview. Gas is paid in VTHO, so
//! a VET transfer draws on two balances and a VTHO transfer on one.
use std::sync::Arc;

use super::protocols::StagedAmount;
use super::*;
use crate::api::thor_rest::{ThorBlock, ThorCall, ThorClient};
use crate::send::payload::SignedPayload;
use crate::send::preview_types::SendPreview;
use crate::send::vechain::{PreparedVechainTransfer, VechainTransferTerms};

/// The gas a clause that runs code is given past what the node's simulation
/// used, as thor's own client gives it: a fifth of it and at least 15,000.
/// Under an exact limit each nested call keeps back a 64th of what remains
/// (EIP-150) and can run out.
fn gas_limit(intrinsic: u64, used: u64) -> Option<u64> {
    let margin = if used == 0 { 0 } else { (used / 5).max(15_000) };
    intrinsic.checked_add(used)?.checked_add(margin)
}

/// The gas a token transfer's code is assumed to use where it cannot be
/// simulated (the sender holds too little to run it): what VTHO's
/// `transfer` used live to a new recipient, rounded up.
const UNSIMULATED_TOKEN_TRANSFER_GAS: u64 = 30_000;

/// The fee cap thor's own client signs: twice the base fee, and the tip. A
/// block raises the base fee by a twenty-fourth at most (see
/// [`MAX_BASE_FEE`]), so twice it stays above the base fee through sixteen
/// full blocks in a row. A transaction pays the base fee and its tip, never
/// more than this, and none lands once the base fee is above it.
fn max_fee_per_gas(base_fee: u128, tip: u128) -> Option<u128> {
    base_fee.checked_mul(2)?.checked_add(tip)
}

/// The most a block's base fee may be, in wei a gas: 10^15, a hundred times
/// the floor thor never lets it fall below (`InitialBaseFee`) and the base
/// gas price before Galactica (`InitialBaseGasPrice`). A full
/// block raises it by a twenty-fourth (an eighth of its excess over a
/// target of three quarters), so it reaches this only after more than a
/// hundred full blocks in a row.
const MAX_BASE_FEE: u128 = 1_000_000_000_000_000;

/// `block`'s base fee, refused above [`MAX_BASE_FEE`], and `tip`, refused
/// above that base fee: twenty times the 5% of it thor's own nodes suggest
/// (`api-priority-fees-percentage`). A transaction pays its tip in full and
/// is signed for up to twice the base fee, so one node's figures above
/// these are refused rather than signed.
fn bounded_fees(block: &ThorBlock, tip: u128) -> Result<(u128, u128), SpectraBridgeError> {
    let base_fee = block
        .base_fee_per_gas
        .ok_or_else(|| SpectraBridgeError::failure("VeChainThor block carries no base fee"))?;
    if base_fee > MAX_BASE_FEE {
        return Err(SpectraBridgeError::failure(format!(
            "VeChainThor asks a base fee of {base_fee} wei a gas, above the {MAX_BASE_FEE} Spectra pays at most"
        )));
    }
    if tip > base_fee {
        return Err(SpectraBridgeError::failure(format!(
            "VeChainThor asks a tip of {tip} wei a gas, above the base fee of {base_fee} Spectra tips at most"
        )));
    }
    Ok((base_fee, tip))
}

/// What a transaction priced on `block` pays per unit of gas: the base fee
/// and the tip.
fn fee_per_gas(block: &ThorBlock, tip: u128) -> Result<u128, SpectraBridgeError> {
    block
        .base_fee_per_gas
        .ok_or_else(|| SpectraBridgeError::failure("VeChainThor block carries no base fee"))?
        .checked_add(tip)
        .ok_or_else(|| SpectraBridgeError::failure("Fee overflow"))
}

/// The VTHO a transaction priced at `per_gas` costs.
fn fee_of(gas: u64, per_gas: u128) -> Result<u128, SpectraBridgeError> {
    u128::from(gas)
        .checked_mul(per_gas)
        .ok_or_else(|| SpectraBridgeError::failure("Fee overflow"))
}

/// The clause `prepared` carries, as a node simulates it.
fn call_of(clause: &(String, u128, Vec<u8>)) -> ThorCall<'_> {
    ThorCall {
        to: &clause.0,
        value: clause.1,
        data: &clause.2,
    }
}

impl WalletService {
    async fn thor_client(
        &self,
        chain: Chain,
        needs: &[EndpointCapability],
    ) -> Result<ThorClient, SpectraBridgeError> {
        Ok(ThorClient::new(self.endpoints_for(chain, needs).await?))
    }

    /// Refuse a transfer the sender's balances cannot pay: the amount from
    /// its own asset, the fee from VTHO, and both from VTHO when VTHO is
    /// what is sent.
    async fn require_vechain_funds(
        &self,
        client: &ThorClient,
        chain: Chain,
        prepared: &PreparedVechainTransfer,
        fee: u128,
    ) -> Result<(), SpectraBridgeError> {
        let account = client.fetch_account(&prepared.sender).await?;
        let pays_own_fee = chain.pays_own_fee(prepared.token.as_deref());
        let vtho_needed = if pays_own_fee {
            prepared.amount.checked_add(fee)
        } else {
            Some(fee)
        }
        .ok_or_else(|| SpectraBridgeError::failure("Amount overflow"))?;
        if account.energy < vtho_needed {
            let vtho = chain.fee_holding_template().symbol;
            let needed =
                crate::amount::decimal::from_units(vtho_needed, u32::from(chain.native_decimals()));
            return Err(if pays_own_fee {
                SpectraBridgeError::failed(
                    "Insufficient %@ for the amount plus the network fee (requires %@ %@).",
                    [vtho.as_str(), needed.as_str(), vtho.as_str()],
                )
            } else {
                SpectraBridgeError::failed(
                    "Insufficient %@ for the %@ network fee (%@ %@).",
                    [
                        vtho.as_str(),
                        chain.chain_display_name(),
                        needed.as_str(),
                        vtho.as_str(),
                    ],
                )
            });
        }
        let held = match &prepared.token {
            None => account.balance,
            Some(_) if pays_own_fee => return Ok(()),
            Some(token) => client.fetch_token_balance(token, &prepared.sender).await?.0,
        };
        if held < prepared.amount {
            return Err(SpectraBridgeError::failure(
                "Insufficient balance for the amount",
            ));
        }
        Ok(())
    }

    pub(super) async fn prepare_vechain(
        &self,
        chain: Chain,
        request: &mut crate::send::SendExecutionRequest,
        sender: &str,
        staged: StagedAmount,
    ) -> Result<PreparedPayload, SpectraBridgeError> {
        if request.memo.is_some() {
            return Err(SpectraBridgeError::failure(
                "VeChainThor transfers carry no memo",
            ));
        }
        let client = ThorClient::new(Arc::clone(&staged.eps));
        let block = client.fetch_best_block().await?;
        let (base_fee, tip) = bounded_fees(&block, client.fetch_priority_fee().await?)?;
        let max_fee = max_fee_per_gas(base_fee, tip)
            .ok_or_else(|| SpectraBridgeError::failure("Fee overflow"))?;
        let block_ref: [u8; 8] = block.id[..8].try_into().expect("8 bytes");
        let nonce: [u8; 8] = rand::random();
        let terms = |gas: u64| VechainTransferTerms {
            sender,
            recipient: &request.to_address,
            token: request.contract_address.as_deref(),
            amount: staged.amount,
            block_ref,
            expiration: crate::registry::THOR_EXPIRATION_BLOCKS,
            max_priority_fee_per_gas: tip,
            max_fee_per_gas: max_fee,
            gas,
            nonce,
        };
        // Priced by simulating the very clause the transaction carries.
        let unpriced =
            crate::send::vechain::prepare_transfer(chain, terms(crate::send::vechain::MAX_TX_GAS))?;
        let clause = unpriced.clause()?;
        let used = client.simulate(sender, call_of(&clause)).await?;
        let gas = gas_limit(crate::send::vechain::intrinsic_gas(&clause.2), used)
            .ok_or_else(|| SpectraBridgeError::failure("Gas overflow"))?;
        let prepared = crate::send::vechain::prepare_transfer(chain, terms(gas))?;
        let fee = fee_of(gas, fee_per_gas(&block, tip)?)?;
        self.require_vechain_funds(&client, chain, &prepared, fee)
            .await?;
        request.fee_amount = Some(crate::amount::decimal::from_units(
            fee,
            u32::from(chain.native_decimals()),
        ));
        Ok(PreparedPayload::Vechain(prepared))
    }

    /// Recheck a prepared transfer against the chain: the same network, a
    /// block still within its expiration, and balances that still pay it.
    pub(super) async fn validate_vechain_state(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        let PreparedPayload::Vechain(prepared) = &stored.prepared else {
            return Ok(());
        };
        let client = self
            .thor_client(
                chain,
                &[
                    EndpointCapability::Verification,
                    EndpointCapability::Balance,
                ],
            )
            .await?;
        if prepared.chain_tag != chain.thor_network()?.chain_tag() {
            return Err(SpectraBridgeError::failure(
                "VeChainThor transaction was prepared for another network",
            ));
        }
        let block = client.fetch_best_block().await?;
        if u64::from(block.number) >= prepared.last_block() {
            return Err(SpectraBridgeError::failure(
                "VeChainThor transaction expired; build and review again",
            ));
        }
        // What the block's base fee and the signed tip cost now, within the
        // signed cap.
        let per_gas =
            fee_per_gas(&block, prepared.max_priority_fee_per_gas)?.min(prepared.max_fee_per_gas);
        self.require_vechain_funds(&client, chain, prepared, fee_of(prepared.gas, per_gas)?)
            .await
    }

    pub(super) async fn sign_staged_vechain(
        &self,
        chain: Chain,
        stored: &StoredSend,
        signer: &crate::service::send_identity::ResolvedSendIdentity,
    ) -> Result<(SignedPayload, Option<String>), SpectraBridgeError> {
        let PreparedPayload::Vechain(prepared) = &stored.prepared else {
            return Err(SpectraBridgeError::failure("Not a VeChainThor transaction"));
        };
        let key = secp256k1::SecretKey::from_slice(signer.private_key_array::<32>()?.as_slice())
            .map_err(|_| SpectraBridgeError::failure("Invalid secp256k1 key"))?;
        let (raw, id) = prepared.sign(chain, &key)?;
        Ok((
            SignedPayload::Hex(format!("0x{}", hex::encode(raw))),
            Some(id),
        ))
    }

    /// Whether a signed transaction can no longer land: the next block is
    /// past its expiration.
    pub(super) async fn vechain_signature_expired(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<bool, SpectraBridgeError> {
        let PreparedPayload::Vechain(prepared) = &stored.prepared else {
            return Ok(false);
        };
        let client = self
            .thor_client(chain, &[EndpointCapability::Verification])
            .await?;
        Ok(u64::from(client.fetch_best_block().await?.number) >= prepared.last_block())
    }

    /// A VeChainThor send's quote: the VTHO a node's simulation of the
    /// transfer of `amount` from `address` to `destination` costs at the
    /// block's base fee and the suggested tip, and what can be sent of VET,
    /// VTHO or the token `token` names (its contract and stored decimals).
    /// A transfer the sender's balance cannot run is priced at its intrinsic
    /// gas, and a token's at a typical transfer's besides.
    ///
    /// VTHO pays its own fee, so its maximum is the balance less the most a
    /// transfer of up to all of it costs: its data's intrinsic gas with
    /// every byte of an amount as wide as the balance non-zero. A
    /// `destination` that is empty or `address` itself names no recipient,
    /// and VTHO is then priced to an account that does not exist yet, whose
    /// creation the transfer pays for, at an address with no zero byte.
    pub(in crate::service) async fn preview_vechain_send(
        &self,
        chain: Chain,
        address: &str,
        destination: &str,
        token: Option<(&str, u8)>,
        amount: u128,
    ) -> Result<SendPreview, SpectraBridgeError> {
        let client = self
            .thor_client(
                chain,
                &[
                    EndpointCapability::Fee,
                    EndpointCapability::Balance,
                    EndpointCapability::Verification,
                ],
            )
            .await?;
        let block = client.fetch_best_block().await?;
        let (_, tip) = bounded_fees(&block, client.fetch_priority_fee().await?)?;
        let account = client.fetch_account(address).await?;
        let (contract, held) = match token {
            None => (None, account.balance),
            Some((contract, stored_decimals)) => {
                let (held, decimals) = client.fetch_token_balance(contract, address).await?;
                if decimals != stored_decimals {
                    return Err(SpectraBridgeError::invalid(
                        "Token precision differs from the stored deployment",
                    ));
                }
                (Some(contract), held)
            }
        };
        let pays_own_fee = chain.pays_own_fee(contract);
        let unnamed;
        let recipient = if pays_own_fee && (destination.trim().is_empty() || destination == address)
        {
            unnamed = format!(
                "0x{}",
                hex::encode(rand::random::<[u8; 20]>().map(|byte| byte.max(1)))
            );
            &unnamed
        } else {
            destination
        };
        let clause_of = |amount: u128| {
            crate::send::vechain::prepare_transfer(
                chain,
                VechainTransferTerms {
                    sender: address,
                    recipient,
                    token: contract,
                    amount,
                    block_ref: block.id[..8].try_into().expect("8 bytes"),
                    expiration: crate::registry::THOR_EXPIRATION_BLOCKS,
                    max_priority_fee_per_gas: 0,
                    max_fee_per_gas: 0,
                    gas: crate::send::vechain::MAX_TX_GAS,
                    nonce: [0; 8],
                },
            )?
            .clause()
        };
        let clause = clause_of(amount.max(1))?;
        // VTHO's transfer uses the same gas for any amount above zero (thor's
        // `native_sub` and `native_add`), so the balance itself is simulated:
        // a transfer of it runs wherever any does.
        let simulated = if pays_own_fee {
            clause_of(held.max(1))?
        } else {
            clause.clone()
        };
        let used = match client.simulate(address, call_of(&simulated)).await {
            Ok(used) => used,
            Err(crate::api::error::ApiError::Rejected(_)) if contract.is_some() => {
                UNSIMULATED_TOKEN_TRANSFER_GAS
            }
            Err(crate::api::error::ApiError::Rejected(_)) => 0,
            Err(error) => return Err(error.into()),
        };
        let per_gas = fee_per_gas(&block, tip)?;
        let fee_with = |data: &[u8]| {
            let gas = gas_limit(crate::send::vechain::intrinsic_gas(data), used)
                .ok_or_else(|| SpectraBridgeError::failure("Gas overflow"))?;
            fee_of(gas, per_gas)
        };
        let fee = fee_with(&clause.2)?;
        let decimals = token.map_or(u32::from(chain.native_decimals()), |(_, d)| u32::from(d));
        let units = |amount: u128| crate::amount::decimal::from_units(amount, decimals);
        let max_sendable = if pays_own_fee {
            // An amount no wider than the balance with no zero byte: no
            // transfer of up to all of it carries more non-zero data.
            let widest = match (128 - held.leading_zeros()).div_ceil(8) {
                0 => 1,
                bytes => u128::MAX >> (128 - 8 * bytes),
            };
            held.saturating_sub(fee_with(&clause_of(widest)?.2)?)
        } else {
            held
        };
        Ok(SendPreview {
            estimated_network_fee: crate::amount::decimal::from_units(
                fee,
                u32::from(chain.native_decimals()),
            ),
            spendable_balance: units(held),
            max_sendable: units(max_sendable),
            fee_basis: Some(crate::error::LocalizableMessage::sentence(
                "Simulated gas at the block's base fee and the suggested tip, paid in VTHO",
            )),
            ..Default::default()
        })
    }
}

#[cfg(test)]
#[path = "../tests/send_stage_vechain.rs"]
mod tests;
