//! XRP Ledger: building, revalidating, signing and expiring its staged
//! transactions.
use super::protocols::{StagedAmount, protocol_u64};
use super::*;
use crate::api::xrpl_json_rpc::XrpPaymentState;
use crate::send::payload::SignedPayload;
use crate::send::payment_memo::PaymentMemo;
use crate::send::preview_types::SendPreview;

/// Refuse a payment of `amount_drops` XRP to a `destination` that is not on
/// the network unless it delivers the base reserve, which creates the
/// account (`tecNO_DST_INSUF_XRP` otherwise, which charges the fee).
pub(in crate::service) fn require_creatable(
    chain: Chain,
    state: &XrpPaymentState,
    destination: &str,
    amount_drops: u64,
) -> Result<(), SpectraBridgeError> {
    let base_reserve = state.sender.reserve_base;
    if !state.destination_exists && amount_drops < base_reserve {
        return Err(SpectraBridgeError::refused(
            "%@ is not on the network yet: a payment of at least %@ %@ creates it.",
            [
                destination.to_string(),
                crate::amount::decimal::from_units(
                    u128::from(base_reserve),
                    u32::from(chain.native_decimals()),
                ),
                chain.coin_symbol().to_string(),
            ],
        ));
    }
    Ok(())
}

/// Refuse a payment of `amount_drops` XRP with `fee_drops` that rippled's
/// `Payment` would fail while charging the fee: one that creates its
/// destination with less than the base reserve (`tecNO_DST_INSUF_XRP`), and
/// one the sender's balance above its reserve does not cover with the fee
/// (`tecUNFUNDED_PAYMENT`). The ledger lets the fee alone dip into the
/// reserve; this keeps the reserve whole, as a signer-list payment does.
fn validate_xrp_payment(
    chain: Chain,
    state: &XrpPaymentState,
    destination: &str,
    amount_drops: u64,
    fee_drops: u64,
) -> Result<(), SpectraBridgeError> {
    require_creatable(chain, state, destination, amount_drops)?;
    if u128::from(amount_drops) + u128::from(fee_drops) > state.sender.spendable() {
        return Err(crate::send::error::SendError::insufficient_funds().into());
    }
    Ok(())
}

impl WalletService {
    /// An XRP send's preview: the open ledger's fee, what the account holds
    /// above its reserve (the base reserve and an owner reserve per object
    /// it owns, from the validated ledger) as spendable, and that less the
    /// fee as the maximum.
    pub(in crate::service) async fn preview_xrp_send(
        &self,
        chain: Chain,
        address: &str,
    ) -> Result<SendPreview, SpectraBridgeError> {
        let fee = self.native_fee_estimate(chain).await?.units;
        let spendable = XrplClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Verification])
                .await?,
        )
        .fetch_reserve_state(address)
        .await?
        .spendable();
        let units = |drops: u128| {
            crate::amount::decimal::from_units(drops, u32::from(chain.native_decimals()))
        };
        Ok(SendPreview {
            estimated_network_fee: units(fee),
            spendable_balance: units(spendable),
            max_sendable: units(spendable.saturating_sub(fee)),
            ..Default::default()
        })
    }

    /// Refuse a payment of XRP the validated ledger, read now, would reject,
    /// as [`validate_xrp_payment`].
    async fn validate_xrp_payment_state(
        &self,
        chain: Chain,
        sender: &str,
        destination: &str,
        amount_drops: u64,
        fee_drops: u64,
    ) -> Result<(), SpectraBridgeError> {
        let state = XrplClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Verification])
                .await?,
        )
        .fetch_payment_state(sender, destination)
        .await?;
        validate_xrp_payment(chain, &state, destination, amount_drops, fee_drops)
    }

    /// Recheck a prepared XRP Ledger transaction against the chain.
    pub(super) async fn validate_xrp_state(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        // The account's master key, which the wallet holds, may have been
        // disabled since the review.
        self.validate_xrp_master_key(chain, &stored.view.sender)
            .await?;
        if matches!(
            stored.prepared,
            PreparedPayload::Xrp { .. } | PreparedPayload::XrpIssuedPayment(_)
        ) {
            self.require_payment_memo(chain, &stored.view.recipient, stored.request.memo.as_ref())
                .await?;
        }
        match &stored.prepared {
            // The sender's balance or reserve, or whether the destination
            // exists, may have changed since the review.
            PreparedPayload::Xrp {
                fee_drops,
                amount_drops,
                ..
            } => {
                self.validate_xrp_payment_state(
                    chain,
                    &stored.view.sender,
                    &stored.view.recipient,
                    *amount_drops,
                    *fee_drops,
                )
                .await?;
            }
            // Every prerequisite again, from the ledger as it is now: a
            // trust line, a freeze, an authorization or an issuer's rate may
            // have changed since the review.
            PreparedPayload::XrpIssuedPayment(prepared) => {
                let fresh = crate::send::xrp_issued::PreparedXrpIssuedPayment::plan(
                    &XrplClient::new(
                        self.endpoints_for(
                            chain,
                            &[
                                EndpointCapability::Verification,
                                EndpointCapability::TokenBalance,
                            ],
                        )
                        .await?,
                    ),
                    &stored.view.sender,
                    &stored.view.recipient,
                    &prepared.asset,
                    &prepared.amount,
                    prepared.fee_drops,
                )
                .await?;
                if !fresh.same_payment(prepared) {
                    return Err(SpectraBridgeError::failure(
                        "The token's issuer fee changed; build and review again",
                    ));
                }
            }
            PreparedPayload::XrpTrustSet(prepared) => {
                let (fresh, _) = crate::send::xrp_issued::PreparedXrpTrustSet::plan(
                    &XrplClient::new(
                        self.endpoints_for(chain, &[EndpointCapability::Verification])
                            .await?,
                    ),
                    &stored.view.sender,
                    &prepared.asset,
                    prepared.removes(),
                    prepared.fee_drops,
                )
                .await?;
                if !fresh.same_change(prepared) {
                    return Err(SpectraBridgeError::failure(
                        "The trust line changed; build and review again",
                    ));
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) async fn prepare_xrp(
        &self,
        chain: Chain,
        request: &mut crate::send::SendExecutionRequest,
        sender: &str,
        staged: StagedAmount,
    ) -> Result<PreparedPayload, SpectraBridgeError> {
        let StagedAmount { eps, amount, .. } = staged;
        let to = request.to_address.as_str();
        let payload = match chain.mainnet_counterpart() {
            Chain::Xrp => {
                self.validate_xrp_master_key(chain, sender).await?;
                let client = XrplClient::new(eps);
                let fee_drops = XrplClient::new(
                    self.endpoints_for(chain, &[EndpointCapability::Fee])
                        .await?,
                )
                .fetch_fee()
                .await?;
                crate::send::xrp::validate_drops(u128::from(fee_drops))?;
                match request.contract_address.as_deref() {
                    Some(asset) => PreparedPayload::XrpIssuedPayment(
                        crate::send::xrp_issued::PreparedXrpIssuedPayment::plan(
                            &XrplClient::new(
                                self.endpoints_for(
                                    chain,
                                    &[
                                        EndpointCapability::Verification,
                                        EndpointCapability::TokenBalance,
                                    ],
                                )
                                .await?,
                            ),
                            sender,
                            to,
                            asset,
                            &request.amount_str,
                            fee_drops,
                        )
                        .await?,
                    ),
                    None => {
                        let amount_drops = protocol_u64(amount)?;
                        self.validate_xrp_payment_state(chain, sender, to, amount_drops, fee_drops)
                            .await?;
                        PreparedPayload::Xrp {
                            sequence: client.fetch_sequence(sender).await?,
                            fee_drops,
                            amount_drops,
                        }
                    }
                }
            }
            _ => {
                return Err(SpectraBridgeError::failure("Not a XRP Ledger network"));
            }
        };
        // The fee read here is the one the payment carries, so it is the
        // one the review states.
        let fee_drops = match &payload {
            PreparedPayload::Xrp { fee_drops, .. } => *fee_drops,
            PreparedPayload::XrpIssuedPayment(payment) => payment.fee_drops,
            _ => return Err(SpectraBridgeError::failure("Not an XRP Ledger payment")),
        };
        request.fee_amount = Some(crate::amount::decimal::from_units(
            u128::from(fee_drops),
            u32::from(chain.native_decimals()),
        ));
        Ok(payload)
    }

    pub(super) async fn sign_staged_xrp(
        &self,
        chain: Chain,
        stored: &StoredSend,
        signer: &crate::service::send_identity::ResolvedSendIdentity,
    ) -> Result<(SignedPayload, Option<String>), SpectraBridgeError> {
        let sequence = match &stored.prepared {
            PreparedPayload::Xrp { sequence, .. }
            | PreparedPayload::XrpAccountDelete { sequence, .. } => *sequence,
            PreparedPayload::XrpIssuedPayment(prepared) => prepared.sequence,
            PreparedPayload::XrpTrustSet(prepared) => prepared.sequence,
            _ => {
                return Err(SpectraBridgeError::failure("Not a XRP Ledger transaction"));
            }
        };
        // Nothing may have been sent from the account since the review. A
        // deletion checks every prerequisite again: the account or its
        // destination may have changed too.
        let unchanged = if let PreparedPayload::XrpAccountDelete { .. } = &stored.prepared {
            let (fresh, ..) = self
                .account_closing(
                    chain,
                    &stored.view.sender,
                    &stored.view.recipient,
                    stored.request.memo.is_some(),
                )
                .await?;
            matches!(fresh, PreparedPayload::XrpAccountDelete { sequence: s, .. } if s == sequence)
        } else {
            true
        };
        // The open ledger the account's sequence is read in is the one the
        // transaction's last ledger is counted from.
        let (current_sequence, current_ledger) = XrplClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Verification])
                .await?,
        )
        .fetch_signing_position(&stored.view.sender)
        .await?;
        let last_ledger_sequence = current_ledger
            .checked_add(crate::send::xrp::LAST_LEDGER_OFFSET)
            .ok_or_else(|| SpectraBridgeError::failure("XRP ledger index out of range"))?;
        if !unchanged || current_sequence != sequence {
            return Err(SpectraBridgeError::failure(
                "XRP sequence changed; build and review again",
            ));
        }
        let key = signer.private_key()?;
        let public = signer
            .public_key_hex
            .as_deref()
            .ok_or_else(|| SpectraBridgeError::failure("Missing XRP public key"))?;
        let tag = || PaymentMemo::destination_tag(stored.request.memo.as_ref());
        let blob = match &stored.prepared {
            PreparedPayload::Xrp {
                fee_drops,
                amount_drops,
                ..
            } => crate::send::xrp::build_signed_payment(
                &stored.view.sender,
                &stored.view.recipient,
                tag()?,
                &crate::send::xrp::PaymentAmount::Drops(*amount_drops),
                None,
                *fee_drops,
                sequence,
                last_ledger_sequence,
                &key,
                public,
            )?,
            PreparedPayload::XrpIssuedPayment(prepared) => {
                let (amount, send_max) = prepared.amounts()?;
                crate::send::xrp::build_signed_payment(
                    &stored.view.sender,
                    &stored.view.recipient,
                    tag()?,
                    &crate::send::xrp::PaymentAmount::Issued(amount),
                    send_max.as_ref(),
                    prepared.fee_drops,
                    sequence,
                    last_ledger_sequence,
                    &key,
                    public,
                )?
            }
            PreparedPayload::XrpTrustSet(prepared) => crate::send::xrp::build_signed_trust_set(
                &stored.view.sender,
                &prepared.limit()?,
                prepared.fee_drops,
                sequence,
                last_ledger_sequence,
                &key,
                public,
            )?,
            PreparedPayload::XrpAccountDelete { fee_drops, .. } => {
                crate::send::xrp::build_signed_account_delete(
                    &stored.view.sender,
                    &stored.view.recipient,
                    tag()?,
                    *fee_drops,
                    sequence,
                    last_ledger_sequence,
                    &key,
                    public,
                )?
            }
            _ => unreachable!("the sequence match above refused every other payload"),
        };
        Ok((SignedPayload::Hex(blob), None))
    }

    /// Whether a signed XRP Ledger transaction can no longer be included:
    /// the network has validated its last ledger.
    pub(super) async fn xrp_signature_expired(
        &self,
        chain: Chain,
        stored: &StoredSend,
    ) -> Result<bool, SpectraBridgeError> {
        let Some(submission) = &stored.submission else {
            return Ok(false);
        };
        let last = crate::send::xrp::last_ledger_sequence(submission.payload.raw_hex()?)?;
        Ok(XrplClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Verification])
                .await?,
        )
        .fetch_validated_ledger_index()
        .await?
            >= last)
    }
}

#[cfg(test)]
#[path = "../tests/send_stage_xrp.rs"]
mod tests;
