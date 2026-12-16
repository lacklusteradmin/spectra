//! Solana: building, revalidating, signing and expiring its staged
//! transactions.
use super::protocols::{StagedAmount, protocol_u64};
use super::*;
use crate::send::payload::SignedPayload;
use base64::{Engine, engine::general_purpose::STANDARD};

impl WalletService {
    /// Recheck a prepared Solana transaction against the chain.
    pub(super) async fn validate_solana_state(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        match &stored.prepared {
            PreparedPayload::Solana(prepared) if stored.view.staking.is_none() => {
                if let Some(token) = &prepared.token {
                    // Read every rule again: a fee, a hook account or an
                    // account state changed since review is a new transfer.
                    let client = SolanaClient::new(
                        self.endpoints_for(
                            chain,
                            &[
                                EndpointCapability::Verification,
                                EndpointCapability::TokenBalance,
                            ],
                        )
                        .await?,
                    );
                    let owner = crate::derivation::solana::decode_b58_32(&stored.view.sender)?;
                    let recipient =
                        crate::derivation::solana::decode_b58_32(&stored.view.recipient)?;
                    let fresh = crate::send::solana_token::PreparedSolanaTokenTransfer::plan(
                        &client,
                        &owner,
                        &recipient,
                        &token.mint,
                        token.decimals,
                        token.amount,
                    )
                    .await?;
                    // The review states the rent of the recipient's account
                    // the transfer opens; opened or closed since, or at
                    // another rent, it would state what is not paid.
                    if fresh.account_rent != token.account_rent {
                        return Err(SpectraBridgeError::failure(
                            "The recipient's token account or its rent changed; build and review again",
                        ));
                    }
                    if !fresh.same_transfer(token)
                        || token.message(&owner, &recipient, &prepared.blockhash)?
                            != prepared.message
                    {
                        return Err(SpectraBridgeError::failure(
                            "The token's transfer fee or hook accounts changed; build and review again",
                        ));
                    }
                } else if prepared.account_seed.is_none() && prepared.stake_rent.is_none() {
                    // A SOL transfer: what its recipient is, and the
                    // sender's SOL, may have changed since review.
                    let client = SolanaClient::new(
                        self.endpoints_for(chain, &[EndpointCapability::Verification])
                            .await?,
                    );
                    let amount = protocol_u64(crate::amount::input::parse_raw_amount(
                        &stored.view.amount,
                        u32::from(chain.native_decimals()),
                    )?)?;
                    crate::send::solana::native_transfer_can_land(
                        &client,
                        &crate::derivation::solana::decode_b58_32(&stored.view.sender)?,
                        &crate::derivation::solana::decode_b58_32(&stored.view.recipient)?,
                        amount,
                    )
                    .await?;
                }
            }
            PreparedPayload::SolanaAccountClosure(closure) => {
                // The owner's SOL may have changed since review: the fee is
                // taken, and what it leaves checked, before the closed
                // accounts' rent comes back.
                let client = SolanaClient::new(
                    self.endpoints_for(chain, &[EndpointCapability::Verification])
                        .await?,
                );
                let fee = client
                    .fetch_staking_message_fee(&closure.transaction.message)
                    .await?;
                if closure.transaction.network_fee != Some(fee) {
                    return Err(SpectraBridgeError::failure(
                        "Network fee changed; build and review again",
                    ));
                }
                let rent = protocol_u64(crate::amount::input::parse_raw_amount(
                    &stored.view.amount,
                    u32::from(chain.native_decimals()),
                )?)?;
                crate::send::solana::sender_pays_fee(
                    &client,
                    &closure.transaction.payer,
                    fee,
                    crate::send::solana::SolDebit::Credit(rent),
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) async fn prepare_solana(
        &self,
        chain: Chain,
        request: &mut crate::send::SendExecutionRequest,
        sender: &str,
        staged: StagedAmount,
    ) -> Result<PreparedPayload, SpectraBridgeError> {
        let StagedAmount {
            decimals, amount, ..
        } = staged;
        let amount_u64 = protocol_u64(amount)?;
        let to = request.to_address.as_str();
        Ok(match chain.mainnet_counterpart() {
            Chain::Solana => PreparedPayload::Solana(
                crate::send::solana::prepare_transfer(
                    &SolanaClient::new(
                        self.endpoints_for(
                            chain,
                            if request.contract_address.is_some() {
                                &[
                                    EndpointCapability::Verification,
                                    EndpointCapability::TokenBalance,
                                ]
                            } else {
                                &[EndpointCapability::Verification]
                            },
                        )
                        .await?,
                    ),
                    sender,
                    to,
                    amount_u64,
                    request
                        .contract_address
                        .as_deref()
                        .map(|mint| (mint, decimals as u8)),
                )
                .await?,
            ),
            _ => {
                return Err(SpectraBridgeError::failure("Not a Solana network"));
            }
        })
    }

    pub(super) async fn sign_staged_solana(
        &self,
        chain: Chain,
        stored: &StoredSend,
        signer: &crate::service::send_identity::ResolvedSendIdentity,
    ) -> Result<(SignedPayload, Option<String>), SpectraBridgeError> {
        let transaction = solana_transaction(&stored.prepared)
            .ok_or_else(|| SpectraBridgeError::failure("Not a Solana transaction"))?;
        if !SolanaClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Verification])
                .await?,
        )
        .blockhash_is_valid(&transaction.blockhash)
        .await?
        {
            return Err(SpectraBridgeError::failure(
                "Solana blockhash expired; build and review again",
            ));
        }
        let raw = transaction.sign(&crate::send::keys::Ed25519Seed::from_hex(
            &signer.private_key_hex,
        )?)?;
        Ok((
            SignedPayload::Base64(STANDARD.encode(&raw)),
            Some(bs58::encode(&raw[1..65]).into_string()),
        ))
    }

    /// The lamports a payment of `mint` to `recipient` deposits to open the
    /// recipient's associated token account, read as the build reads it:
    /// the rent-exempt minimum of the account the mint's program creates,
    /// and at least one lamport. `None` when that account exists.
    pub(in crate::service) async fn solana_account_rent(
        &self,
        chain: Chain,
        recipient: &str,
        mint: &str,
    ) -> Result<Option<u64>, SpectraBridgeError> {
        let client = SolanaClient::new(
            self.endpoints_for(
                chain,
                &[
                    EndpointCapability::Verification,
                    EndpointCapability::TokenBalance,
                ],
            )
            .await?,
        );
        let transfer_mint = client.fetch_transfer_mint(mint).await?;
        let account = crate::send::solana::derive_associated_token_account(
            &crate::derivation::solana::decode_b58_32(recipient)?,
            &crate::derivation::solana::decode_b58_32(mint)?,
            &transfer_mint.program,
        )?;
        if client
            .fetch_transfer_token_account(&bs58::encode(account).into_string())
            .await?
            .is_some()
        {
            return Ok(None);
        }
        Ok(Some(
            client
                .fetch_rent_exemption(transfer_mint.account_len)
                .await?
                .max(1),
        ))
    }

    /// Whether a signed Solana transaction can no longer land.
    pub(super) async fn solana_signature_expired(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<bool, SpectraBridgeError> {
        let Some(transaction) = solana_transaction(&stored.prepared) else {
            return Ok(false);
        };
        Ok(!SolanaClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Verification])
                .await?,
        )
        .blockhash_is_valid(&transaction.blockhash)
        .await?)
    }
}

#[cfg(test)]
#[path = "../tests/send_stage_solana.rs"]
mod tests;

/// The transaction a Solana payload signs: a transfer's own, or the one that
/// closes token accounts.
fn solana_transaction(
    prepared: &PreparedPayload,
) -> Option<&crate::send::solana::PreparedSolanaTransaction> {
    match prepared {
        PreparedPayload::Solana(transaction) => Some(transaction),
        PreparedPayload::SolanaAccountClosure(closure) => Some(&closure.transaction),
        _ => None,
    }
}
