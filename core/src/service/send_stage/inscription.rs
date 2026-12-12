//! A Bitcoin wallet's Ordinals inscriptions, as its NFTs. Which outputs of
//! the wallet's addresses hold inscriptions is the Ordinals indexer's
//! answer. An inscription sits on one satoshi of the output holding it, so
//! sending one spends that output first and pays its whole value to the
//! recipient first: every satoshi of it, the inscribed one included, lands
//! in the recipient's output. The fee comes from the wallet's plain coins,
//! and anything else the output carries would go with it, so an output
//! holding a second inscription or a rune is refused.

use super::utxo::{change_dust, select};
use super::*;
use crate::api::unisat_open_api::InscriptionLocation;
use crate::api::utxo::UtxoInput;
use crate::registry::NftStandard;
use crate::send::account_utxo::PreparedAccountTransfer;
use crate::send::stages::{
    AssetTransferTerms, NewArtifact, PreparedPayload, SendArtifactReview, StoredSend,
    UtxoPreparedInput, WalletOperation,
};

/// The smallest value the network relays an output of `script` at. On a
/// network with Bitcoin Core's dust rule it is Core's `GetDustThreshold` at
/// the 3 sat/vB dust relay rate: the output's own size and the input that
/// spends it, 67 bytes for a witness program and 148 otherwise, so 294 for
/// P2WPKH, 330 for P2WSH and P2TR, 540 for P2SH and 546 for P2PKH.
pub(super) fn postage_dust(chain: Chain, script: &[u8]) -> Result<u64, SpectraBridgeError> {
    /// The threshold of a P2PKH output at Core's rate, which the registry
    /// states for every script of such a network.
    const CORE_P2PKH_DUST: u64 = 546;
    const DUST_RELAY_SATS_PER_VBYTE: u64 = 3;
    let threshold = chain.relay_dust_threshold()?;
    if threshold != CORE_P2PKH_DUST {
        return Ok(threshold);
    }
    let witness_program = matches!(
        script,
        [version, length, program @ ..]
            if (*version == 0 || (0x51..=0x60).contains(version))
                && (2..=40).contains(&program.len())
                && usize::from(*length) == program.len()
    );
    // Value, the script's length byte and the script.
    let output = 8 + 1 + script.len() as u64;
    let spend = if witness_program { 67 } else { 148 };
    Ok((output + spend) * DUST_RELAY_SATS_PER_VBYTE)
}

impl WalletService {
    /// The inscriptions held by the outputs of the wallet's addresses on
    /// `chain`, as NFTs: each its id as the contract and its number as the
    /// token id.
    pub(in crate::service) async fn inscription_nfts(
        &self,
        wallet_id: &str,
        chain: Chain,
    ) -> Result<crate::service::wallet_nfts::WalletNfts, SpectraBridgeError> {
        let ordinals = self.ordinals_client(chain).await?;
        let client = self.utxo_client(chain, &[EndpointCapability::Utxo]).await?;
        let mut nfts = Vec::new();
        let mut complete = true;
        for address in self
            .known_utxo_addresses(wallet_id.to_string(), chain)
            .await?
        {
            // Only an address with outputs can hold an inscription.
            if client.fetch_utxos(&address).await?.is_empty() {
                continue;
            }
            let listed = ordinals.fetch_inscribed_outputs(&address).await?;
            complete &= listed.complete;
            for output in listed.items {
                for inscription in output.inscriptions {
                    nfts.push(crate::service::wallet_nfts::WalletNft {
                        standard: NftStandard::Ordinals,
                        contract: inscription.id,
                        token_id: inscription.number.to_string(),
                        quantity: "1".into(),
                        collection: String::new(),
                        symbol: crate::catalog::tokens::nft_symbol(""),
                        name: None,
                    });
                }
            }
        }
        Ok(crate::service::wallet_nfts::WalletNfts {
            chain,
            nfts,
            complete,
        })
    }

    /// Build the send of the inscription `id`, numbered `number`, to
    /// `recipient`: the output holding it spent first and paid whole to the
    /// recipient first, the fee from the wallet's plain coins at the
    /// network's rate, any change back to `owner`.
    pub(in crate::service) async fn build_inscription_transfer(
        &self,
        wallet_id: &str,
        chain: Chain,
        owner: &str,
        id: &str,
        number: &str,
        quantity: &str,
        recipient: &str,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        if self
            .stored_wallet(wallet_id)
            .await?
            .multisig_policy
            .is_some()
        {
            return Err(SpectraBridgeError::invalid(
                "A multisig wallet spends from its Multisig page, where its signers sign.",
            ));
        }
        if quantity != "1" {
            return Err(SpectraBridgeError::invalid(
                "An inscription is sent one at a time.",
            ));
        }
        if !crate::send::flow::is_valid_send_address(chain, recipient.to_string()) {
            return Err(SpectraBridgeError::refused(
                "Not an address on %@: %@",
                [chain.chain_display_name(), recipient],
            ));
        }
        let ordinals = self.ordinals_client(chain).await?;
        let location = ordinals
            .fetch_inscription(id)
            .await?
            .filter(|location| location.number.to_string() == number.trim())
            .ok_or_else(|| {
                SpectraBridgeError::refused(
                    "The Ordinals indexer does not know inscription %@.",
                    [id],
                )
            })?;
        let sources = self.account_utxo_send_sources(wallet_id, chain).await?;
        let input = self
            .holding_input(wallet_id, chain, &sources, &location)
            .await?;
        let recipient = recipient.trim();
        let (script, silent) = crate::send::account_utxo::payment_script(chain, recipient)?;
        let silent_payments = silent
            .map(|address| crate::send::account_utxo::SilentPaymentOutput { output: 0, address })
            .into_iter()
            .collect();
        let postage = input.utxo.value;
        // The recipient's output is the inscription's whole output and
        // nothing more, so one below the dust threshold of the recipient's
        // kind of address would not be relayed.
        let dust = postage_dust(chain, &script)?;
        if postage < dust {
            let symbol = chain.coin_symbol();
            let coins = |sats: u64| {
                crate::amount::decimal::from_units(
                    u128::from(sats),
                    u32::from(chain.native_decimals()),
                )
            };
            return Err(SpectraBridgeError::refused(
                "The inscription's output holds %@ %@, below the %@ %@ the network relays to this kind of address.",
                [
                    coins(postage).as_str(),
                    symbol,
                    coins(dust).as_str(),
                    symbol,
                ],
            ));
        }
        let change_script = crate::send::account_utxo::source_script(chain, owner)?;
        let selection = select(
            vec![input],
            self.account_inputs(chain, wallet_id).await?,
            &[(script.clone(), postage)],
            &self.account_fee_policy(chain, None).await?,
            &change_script,
            change_dust(chain)?,
            None,
        )?;
        let mut outputs = vec![(script, postage)];
        if selection.change > 0 {
            outputs.push((change_script, selection.change));
        }
        let prepared = PreparedAccountTransfer {
            inputs: selection.inputs,
            outputs,
            fee: selection.fee,
            protocol: self.account_protocol(chain).await?,
            silent_payments,
        };
        prepared.validate()?;
        let units = |sats: u64| {
            crate::amount::decimal::from_units(u128::from(sats), u32::from(chain.native_decimals()))
        };
        let review = SendArtifactReview {
            transfer_terms: Some(AssetTransferTerms {
                debited: "1".into(),
                received: "1".into(),
                fee: "0".into(),
                hook_program: None,
                carried_native: Some(units(postage)),
                recipient_registration: None,
            }),
            ..SendArtifactReview::default()
        };
        let request = crate::send::SendExecutionRequest {
            chain_id: chain,
            wallet_id: wallet_id.to_string(),
            password: None,
            to_address: recipient.to_string(),
            amount_str: "1".into(),
            contract_address: None,
            token_standard: None,
            token_decimals: Some(0),
            fee_rate_svb: None,
            fee_sat: None,
            gas_budget: None,
            fee_amount: None,
            evm_overrides: None,
            memo: None,
            coins: Vec::new(),
            additional_payments: Vec::new(),
            fee_priority: None,
        };
        self.save_prepared_send(NewArtifact {
            sender: owner.to_string(),
            asset: location.id.clone(),
            symbol: crate::catalog::tokens::nft_symbol(""),
            staking: None,
            operation: Some(WalletOperation::TransferNft {
                contract: location.id,
                standard: NftStandard::Ordinals,
                token_id: location.number.to_string(),
                quantity: "1".into(),
                collection: String::new(),
            }),
            review,
            signing_payload_hex: String::new(),
            request,
            prepared: PreparedPayload::AccountTransfer(prepared),
        })
        .await
    }

    /// Before signing an inscription's send: the output it spends first
    /// still holds the inscription, and nothing else, and is still the
    /// wallet's to spend.
    pub(super) async fn validate_inscription_transfer(
        &self,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        let Some(WalletOperation::TransferNft {
            contract,
            standard: NftStandard::Ordinals,
            ..
        }) = &stored.view.operation
        else {
            return Ok(());
        };
        let PreparedPayload::AccountTransfer(prepared) = &stored.prepared else {
            return Err(SpectraBridgeError::invalid("Expected an account transfer"));
        };
        let chain = stored.view.chain_id;
        let location = self
            .ordinals_client(chain)
            .await?
            .fetch_inscription(contract)
            .await?
            .ok_or_else(|| {
                SpectraBridgeError::refused(
                    "The Ordinals indexer does not know inscription %@.",
                    [contract.as_str()],
                )
            })?;
        let sources = self
            .account_utxo_send_sources(&stored.view.wallet_id, chain)
            .await?;
        let input = self
            .holding_input(&stored.view.wallet_id, chain, &sources, &location)
            .await?;
        let first = prepared.inputs.first();
        if first.map(|first| (&first.utxo, &first.source)) != Some((&input.utxo, &input.source)) {
            return Err(SpectraBridgeError::failure(
                "The inscription has moved; build and review again",
            ));
        }
        Ok(())
    }

    /// The wallet's input spending the output that holds the inscription at
    /// `location`: refused unless the output is confirmed, unspent, paid to
    /// one of `sources`, not frozen, and holds that inscription alone and no
    /// rune.
    async fn holding_input(
        &self,
        wallet_id: &str,
        chain: Chain,
        sources: &[crate::send::stages::UtxoSendSource],
        location: &InscriptionLocation,
    ) -> Result<UtxoPreparedInput, SpectraBridgeError> {
        let output = &location.output;
        let source = sources
            .iter()
            .find(|source| source.script_pubkey == output.script_pubkey)
            .filter(|_| !output.spent)
            .ok_or_else(|| {
                SpectraBridgeError::refused(
                    "This wallet does not hold inscription %@.",
                    [location.id.as_str()],
                )
            })?;
        if !output.confirmed {
            return Err(SpectraBridgeError::refused(
                "Inscription %@ is in an output that has not confirmed; send it once it does.",
                [location.id.as_str()],
            ));
        }
        if output.inscriptions.len() > 1 {
            return Err(SpectraBridgeError::refused(
                "The output holding inscription %@ holds %@ inscriptions, which would all go with it.",
                [location.id.clone(), output.inscriptions.len().to_string()],
            ));
        }
        if self
            .frozen_outpoints(wallet_id, chain)
            .await?
            .contains(&(location.txid.to_string(), location.vout))
        {
            return Err(SpectraBridgeError::invalid(
                "The output holding this inscription is frozen; thaw it to send it",
            ));
        }
        if !self
            .ordinals_client(chain)
            .await?
            .fetch_output_runes(location.txid, location.vout)
            .await?
            .is_empty()
        {
            return Err(SpectraBridgeError::refused(
                "The output holding inscription %@ also holds runes, which would go with it.",
                [location.id.as_str()],
            ));
        }
        Ok(UtxoPreparedInput {
            utxo: UtxoInput {
                txid: location.txid,
                vout: location.vout,
                value: output.value,
                script_pubkey: output.script_pubkey.clone(),
            },
            source: source.clone(),
        })
    }
}
