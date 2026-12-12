//! Litecoin spends every known source in the wallet's selected account,
//! to a transparent address or, by a peg-in, to an MWEB one.
use super::*;
use crate::send::litecoin_mweb::prepared::{CanonicalRecipient, PreparedPegIn};
use crate::send::payload::{PreparedSubmission, SignedPayload};
use crate::send::stages::{
    PreparedAccountUtxoTransaction, PreparedPayload, StoredSend, UtxoPreparedInput,
};
use zeroize::Zeroizing;

impl WalletService {
    /// Every confirmed output of the wallet's account, as any account
    /// network's ([`Self::account_inputs`]), within Litecoin's money range.
    pub(in crate::service) async fn collect_litecoin_inputs(
        &self,
        chain: Chain,
        wallet_id: &str,
    ) -> Result<Vec<UtxoPreparedInput>, SpectraBridgeError> {
        let inputs = self.account_inputs(chain, wallet_id).await?;
        crate::send::litecoin::validate_ltc_values(
            chain,
            inputs.iter().map(|input| input.utxo.value),
        )?;
        Ok(inputs)
    }

    /// A transparent payment, or for an MWEB recipient a peg-in to it.
    /// `fee_sat` is the whole network fee: a peg-in's is the canonical
    /// transaction's and its kernel's.
    pub(in crate::service) async fn prepare_litecoin(
        &self,
        chain: Chain,
        request: &crate::send::SendExecutionRequest,
        sender: &str,
        amount: u64,
    ) -> Result<PreparedPayload, SpectraBridgeError> {
        // Parse before provider reads.
        let recipient = CanonicalRecipient::parse(chain, &request.to_address)?;
        if amount < recipient.minimum_amount(chain)? {
            return Err(SpectraBridgeError::invalid(
                "Litecoin recipient amount is below the dust threshold",
            ));
        }
        let mweb_fee = recipient.mweb_fee()?;
        let inputs = self
            .collect_litecoin_inputs(chain, &request.wallet_id)
            .await?;
        if inputs.is_empty() {
            return Err(SpectraBridgeError::failure("No spendable inputs"));
        }
        let change_script =
            crate::derivation::utxo_address::parse_utxo_address(chain, sender)?.script_pubkey();
        let vsize = crate::send::litecoin::estimate_ltc_vsize(
            inputs.iter().map(|i| i.utxo.script_pubkey.as_slice()),
            recipient.script_len(),
            Some(&change_script),
        )?;
        let rate_fee = request
            .fee_rate_svb
            .as_deref()
            .map(|rate| fee_for_vsize(rate, vsize))
            .transpose()?;
        let mut fee = match request.fee_sat {
            Some(whole) => {
                let fee = whole
                    .checked_sub(mweb_fee)
                    .filter(|fee| *fee > 0)
                    .ok_or_else(|| SpectraBridgeError::invalid("Invalid fee"))?;
                if rate_fee.is_some_and(|minimum| fee < minimum) {
                    return Err(SpectraBridgeError::invalid(
                        "Litecoin fee changed; build and review again",
                    ));
                }
                fee
            }
            None => match rate_fee {
                Some(fee) => fee,
                None => super::utxo::fee_or_static(chain, None)?.max(vsize),
            },
        };
        // The ceiling every UTXO network's rate is held to, whichever of
        // the reviewed rate and the reviewed fee set this one.
        if fee > super::utxo::MAX_FEE_RATE.saturating_mul(vsize) {
            return Err(SpectraBridgeError::invalid("Invalid fee rate"));
        }
        let paid = amount
            .checked_add(mweb_fee)
            .ok_or_else(|| SpectraBridgeError::invalid("Amount overflow"))?;
        let change = crate::send::accounting::checked_change(
            inputs.iter().map(|i| i.utxo.value),
            paid,
            fee,
        )?;
        if change < crate::send::litecoin::litecoin_dust_threshold(chain, &change_script)? {
            fee = fee
                .checked_add(change)
                .ok_or_else(|| SpectraBridgeError::invalid("Fee overflow"))?;
        }
        Ok(match recipient {
            CanonicalRecipient::Script(recipient_script) => {
                PreparedPayload::Litecoin(PreparedAccountUtxoTransaction {
                    inputs,
                    amount,
                    fee,
                    recipient_script,
                })
            }
            CanonicalRecipient::PegIn => PreparedPayload::LitecoinPegIn(PreparedPegIn {
                inputs,
                recipient: request.to_address.clone(),
                amount,
                mweb_fee,
                canonical_fee: fee,
            }),
        })
    }

    pub(super) async fn sign_litecoin(
        &self,
        chain: Chain,
        stored: &StoredSend,
        signer: &crate::service::send_identity::ResolvedSendIdentity,
    ) -> Result<PreparedSubmission, SpectraBridgeError> {
        let PreparedPayload::Litecoin(prepared) = &stored.prepared else {
            return Err(SpectraBridgeError::invalid("Expected Litecoin transaction"));
        };
        let keys = self
            .unspent_input_keys(chain, &prepared.inputs, signer, &Default::default())
            .await?;
        let raw = sign_inputs(
            chain,
            &prepared.inputs,
            &keys,
            &prepared.recipient_script,
            prepared.amount,
            prepared.fee,
            &stored.view.sender,
            signer,
        )?;
        let raw = hex::encode(raw);
        Ok(PreparedSubmission {
            transaction_hash: crate::send::payload::bitcoin_transaction_id(&raw),
            payload: SignedPayload::Hex(raw),
            nonce: None,
        })
    }

    /// Sign a reviewed peg-in: its MWEB half, then the canonical transaction
    /// paying the script its kernel makes.
    pub(super) async fn sign_litecoin_pegin(
        &self,
        chain: Chain,
        stored: &StoredSend,
        signer: &crate::service::send_identity::ResolvedSendIdentity,
    ) -> Result<PreparedSubmission, SpectraBridgeError> {
        let PreparedPayload::LitecoinPegIn(prepared) = &stored.prepared else {
            return Err(SpectraBridgeError::invalid("Expected a Litecoin peg-in"));
        };
        let keys = self
            .unspent_input_keys(chain, &prepared.inputs, signer, &Default::default())
            .await?;
        let signed =
            crate::send::litecoin_mweb::prepared::sign_pegin(chain, prepared, |script, value| {
                sign_inputs(
                    chain,
                    &prepared.inputs,
                    &keys,
                    script,
                    value,
                    prepared.canonical_fee,
                    &stored.view.sender,
                    signer,
                )
            })?;
        Ok(PreparedSubmission {
            payload: SignedPayload::Hex(hex::encode(signed.raw)),
            transaction_hash: Some(signed.txid),
            nonce: None,
        })
    }
}

/// The canonical transaction paying `to_script` `amount`, with change to
/// the sender, signed with each input's key.
#[allow(clippy::too_many_arguments)]
fn sign_inputs(
    chain: Chain,
    inputs: &[UtxoPreparedInput],
    keys: &[Zeroizing<Vec<u8>>],
    to_script: &[u8],
    amount: u64,
    fee: u64,
    sender: &str,
    signer: &crate::service::send_identity::ResolvedSendIdentity,
) -> Result<Vec<u8>, crate::send::error::SendError> {
    let signing_inputs: Vec<_> = inputs
        .iter()
        .zip(keys)
        .map(|(input, key)| crate::send::litecoin::LtcSigningInput {
            utxo: &input.utxo,
            private_key: key,
        })
        .collect();
    let change_key = Zeroizing::new(hex::decode(signer.private_key_hex.as_str())?);
    crate::send::litecoin::sign_ltc_inputs_with_output_script(
        chain,
        &signing_inputs,
        to_script,
        amount,
        fee,
        sender,
        &change_key,
    )
}

/// Exact decimal sat/vB multiplication, rounded up once to whole satoshis.
pub(in crate::service) fn fee_for_vsize(rate: &str, vsize: u64) -> Result<u64, SpectraBridgeError> {
    let invalid = || SpectraBridgeError::invalid("Invalid fee rate");
    let rate = crate::amount::decimal::canonical(rate)
        .filter(|rate| rate != "0")
        .ok_or_else(invalid)?;
    let (whole, fraction) = rate.split_once('.').unwrap_or((&rate, ""));
    let numerator: u128 = format!("{whole}{fraction}")
        .parse()
        .map_err(|_| invalid())?;
    let denominator = 10u128
        .checked_pow(fraction.len().try_into().map_err(|_| invalid())?)
        .ok_or_else(invalid)?;
    let product = numerator
        .checked_mul(u128::from(vsize))
        .ok_or_else(invalid)?;
    let rounded = (product / denominator)
        .checked_add(u128::from(product % denominator != 0))
        .ok_or_else(invalid)?;
    u64::try_from(rounded).map_err(|_| invalid())
}

#[cfg(test)]
#[path = "../tests/send_stage_litecoin.rs"]
mod tests;
