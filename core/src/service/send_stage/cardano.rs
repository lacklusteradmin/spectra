//! Cardano: building, revalidating, signing and expiring its staged
//! transactions.
use super::protocols::{StagedAmount, protocol_u64};
use super::*;
use crate::api::error::ApiError;
use crate::send::payload::SignedPayload;

impl WalletService {
    pub(super) async fn prepare_cardano(
        &self,
        chain: Chain,
        request: &mut crate::send::SendExecutionRequest,
        sender: &str,
        staged: StagedAmount,
    ) -> Result<PreparedPayload, SpectraBridgeError> {
        let StagedAmount { eps, amount, .. } = staged;
        let amount_u64 = protocol_u64(amount)?;
        let to = request.to_address.as_str();
        let prepared = match chain.mainnet_counterpart() {
            Chain::Cardano => {
                let client = KoiosClient::new(eps);
                let transfer = match request.contract_address.as_deref() {
                    Some(asset) => crate::send::cardano::CardanoTransfer::Asset {
                        asset: crate::registry::cardano_asset::CardanoAssetId::parse(asset)?,
                        quantity: amount_u64,
                    },
                    None => crate::send::cardano::CardanoTransfer::Ada(amount_u64),
                };
                let message = crate::send::cardano::message_lines(
                    crate::send::payment_memo::PaymentMemo::text(request.memo.as_ref(), chain)?,
                );
                let utxos = self.cardano_inputs(chain, sender).await?;
                crate::send::cardano::PreparedCardanoTransaction::plan(
                    &utxos,
                    &client.fetch_protocol_params().await?,
                    sender,
                    to,
                    &transfer,
                    client
                        .fetch_latest_slot()
                        .await?
                        .checked_add(7200)
                        .ok_or_else(|| SpectraBridgeError::failure("Slot overflow"))?,
                    None,
                    &message,
                )?
            }
            _ => {
                return Err(SpectraBridgeError::failure("Not a Cardano network"));
            }
        };
        // The fee the transaction body states, with any change too small
        // to stand as an output, is the one the review states.
        request.fee_amount = Some(crate::amount::decimal::from_units(
            u128::from(prepared.fee),
            u32::from(chain.native_decimals()),
        ));
        Ok(PreparedPayload::Cardano(prepared))
    }

    pub(super) async fn sign_staged_cardano(
        &self,
        chain: Chain,
        stored: &StoredSend,
        signer: &crate::service::send_identity::ResolvedSendIdentity,
    ) -> Result<(SignedPayload, Option<String>), SpectraBridgeError> {
        let eps = self
            .endpoints_for(chain, &[EndpointCapability::Verification])
            .await?;
        Ok(match &stored.prepared {
            PreparedPayload::Cardano(prepared) => {
                let client = KoiosClient::new(eps);
                if client.fetch_latest_slot().await? >= prepared.ttl {
                    return Err(SpectraBridgeError::failure(
                        "Cardano transaction expired; build and review again",
                    ));
                }
                // Every input still unspent with the value it was reviewed
                // with, and the fee and outputs still what the protocol asks.
                let current = self.cardano_inputs(chain, &stored.view.sender).await?;
                for input in &prepared.inputs {
                    if !current.contains(input) {
                        return Err(SpectraBridgeError::failure(
                            "Cardano input changed; build and review again",
                        ));
                    }
                }
                prepared
                    .clone()
                    .within_limits(&client.fetch_protocol_params().await?)?;
                let own = signer.private_key_array::<64>()?;
                let own_public = decode_hex_array::<32>(
                    signer
                        .public_key_hex
                        .as_deref()
                        .ok_or_else(|| SpectraBridgeError::failure("Missing Cardano public key"))?,
                    "Cardano public key",
                )?;
                // The wallet's own key signs for its address, and its
                // account's key at each other input's path for that one.
                let mut derived = Vec::new();
                for address in prepared.input_addresses() {
                    let input = prepared
                        .inputs
                        .iter()
                        .find(|input| input.address == address)
                        .expect("an input of each address");
                    derived.push(match input.path {
                        None => None,
                        Some(path) => {
                            let account = signer.cardano_account.as_ref().ok_or_else(|| {
                                SpectraBridgeError::failure(
                                    "Only a phrase wallet signs for its account's other addresses",
                                )
                            })?;
                            Some(crate::derivation::cardano::payment_signing_key(
                                account, path,
                            )?)
                        }
                    });
                }
                // A staking transaction's stake key signs last.
                let stake = match &prepared.staking {
                    None => None,
                    Some(_) => Some(crate::derivation::cardano::stake_signing_key(
                        signer.cardano_account.as_ref().ok_or_else(|| {
                            SpectraBridgeError::failure(
                                "Only a phrase wallet signs with its stake key",
                            )
                        })?,
                    )?),
                };
                let keys: Vec<(&[u8; 64], [u8; 32])> = derived
                    .iter()
                    .map(|key| match key {
                        Some((private, public)) => (&**private, *public),
                        None => (&*own, own_public),
                    })
                    .chain(stake.iter().map(|(private, public)| (&**private, *public)))
                    .collect();
                let raw = prepared.sign(&keys)?;
                (
                    SignedPayload::Hex(raw),
                    Some(hex::encode(prepared.transaction_hash()?)),
                )
            }
            _ => {
                return Err(SpectraBridgeError::failure("Not a Cardano transaction"));
            }
        })
    }

    /// Whether a signed Cardano transaction can no longer land.
    pub(super) async fn cardano_signature_expired(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<bool, SpectraBridgeError> {
        let endpoints = self
            .endpoints_for(chain, &[EndpointCapability::Verification])
            .await?;
        Ok(match &stored.prepared {
            PreparedPayload::Cardano(prepared) => {
                KoiosClient::new(endpoints).fetch_latest_slot().await? >= prepared.ttl
            }
            _ => false,
        })
    }
}

impl WalletService {
    /// Every unspent output of the wallet at `address`, across its
    /// account's used addresses, with the assets each holds and where its
    /// key is.
    pub(in crate::service) async fn cardano_inputs(
        &self,
        chain: Chain,
        address: &str,
    ) -> Result<Vec<crate::send::cardano::CardanoInput>, SpectraBridgeError> {
        let client = KoiosClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Utxo])
                .await?,
        );
        let owned = self
            .cardano_owned_addresses(&client, chain, address)
            .await?;
        client
            .fetch_utxos(&crate::service::cardano_account::addresses(&owned))
            .await?
            .into_iter()
            .map(|utxo| {
                let path = owned
                    .iter()
                    .find(|owned| owned.address == utxo.address)
                    .and_then(|owned| owned.path);
                Ok(crate::send::cardano::CardanoInput {
                    address: utxo.address,
                    path,
                    assets: utxo
                        .assets
                        .iter()
                        .map(|asset| {
                            Ok(crate::send::cardano::CardanoAssetAmount {
                                asset: asset.id()?.identifier(),
                                quantity: asset.amount()?,
                            })
                        })
                        .collect::<Result<_, ApiError>>()?,
                    tx_hash: utxo.tx_hash,
                    tx_index: utxo.tx_index,
                    lovelace: utxo.lovelace,
                })
            })
            .collect()
    }
}

/// Decode a hex string of an exact byte length. Replaces repeated
/// per-arm hex decoding and fixed-length conversion boilerplate. Includes
/// the field name in both the
/// "not hex" and "wrong length" error variants.
pub(super) fn decode_hex_array<const N: usize>(
    hex_str: &str,
    field_name: &str,
) -> Result<[u8; N], SpectraBridgeError> {
    let bytes = hex::decode(hex_str)
        .map_err(|e| SpectraBridgeError::failure(format!("{field_name} hex decode: {e}")))?;
    bytes.try_into().map_err(|v: Vec<u8>| {
        SpectraBridgeError::failure(format!(
            "{field_name} wrong length: expected {N} bytes, got {}",
            v.len()
        ))
    })
}

#[cfg(test)]
#[path = "../tests/send_stage_cardano.rs"]
mod tests;
