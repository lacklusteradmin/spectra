//! Core-owned Build → Sign → Broadcast. No stage rebuilds a reviewed transaction.
use super::*;
use crate::api::endpoint::EndpointApi;
use crate::send::stages::*;
use crate::store::wallet_domain::TransactionStatus;
use zeroize::Zeroizing;

mod algorand;
mod aptos;
mod cardano;
pub(super) mod cosmos;
mod evm;
mod fee_bump;
mod filecoin;
mod hedera;
mod icp;
mod inscription;
pub(super) mod litecoin;
mod near;
mod peercoin;
mod protocols;
mod runes;
mod solana;
mod starknet;
mod stellar;
mod substrate;
mod sui;
mod tezos;
mod ton;
mod tron;
pub(super) mod utxo;
mod vechain;
pub(super) mod xrp;

#[cfg(test)]
#[path = "../tests/send_stage.rs"]
mod tests;

/// The one action that moves a staged transaction on. A node's acceptance is
/// not a confirmation, but it ends what the stages can do: the history
/// record follows the transaction from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum SendNextStep {
    /// Built, and waiting for its signature.
    Sign,
    /// Signed and never submitted: nodes are chosen and it is broadcast.
    Broadcast,
    /// Submitted, and no node accepted it: the same signed transaction goes
    /// again, when `can_rebroadcast` allows.
    Rebroadcast,
    /// A node accepted it, or the chain has settled it.
    Done,
}

/// Where a staged transaction stands, as every page that shows one says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, uniffi::Enum)]
#[serde(rename_all = "snake_case")]
pub enum SendStatus {
    /// Built, and waiting for its signature.
    AwaitingSignature,
    /// Signed and never submitted.
    Signed,
    /// Submitted, and every node refused it.
    Rejected,
    /// Submitted, no node accepted it, and at least one may have: whether it
    /// is on the network is not known.
    Uncertain,
    /// A node accepted it and the chain has not settled it. Acceptance is not
    /// confirmation.
    AwaitingConfirmation,
    /// The chain confirmed it.
    Confirmed,
    /// The chain refused it.
    Failed,
}

/// A staged transaction as a front end acts on it: the artifact, its
/// history record once it was submitted, where it stands and what core
/// allows next.
#[derive(Debug, Clone, Serialize, uniffi::Record)]
pub struct SendProgress {
    pub artifact: SendArtifact,
    /// The history record, once the transaction was submitted.
    pub transaction: Option<crate::store::persistence_models::TransactionRecord>,
    pub status: SendStatus,
    pub next: SendNextStep,
    /// The same signed transaction can go to nodes again: it was submitted,
    /// and its record allows a rebroadcast.
    pub can_rebroadcast: bool,
    /// A submitted staking action that did not complete can be rebuilt from
    /// its saved intent (`repair_staking`).
    pub can_repair: bool,
    /// A submitted staking action whose execution is not settled can have its
    /// status read again (`recheck_staking`).
    pub can_recheck: bool,
}

impl SendProgress {
    pub(crate) fn of(
        artifact: SendArtifact,
        transaction: Option<crate::store::persistence_models::TransactionRecord>,
    ) -> Self {
        let submitted = !artifact.attempts.is_empty();
        // A record speaks for what was submitted. A repaired staking action
        // keeps its id but has been rebuilt since its record was written,
        // and has no submission of its own yet.
        let transaction = transaction.filter(|record| submitted && record.id == artifact.id);
        let status = transaction.as_ref().map(|record| record.status);
        let signed = artifact.stage == SendStage::Signed;
        let outcome = |wanted| {
            artifact
                .attempts
                .iter()
                .any(|attempt| attempt.outcome == wanted)
        };
        let shown = match status {
            Some(TransactionStatus::Confirmed) => SendStatus::Confirmed,
            Some(TransactionStatus::Failed) => SendStatus::Failed,
            _ if !signed => SendStatus::AwaitingSignature,
            _ if !submitted => SendStatus::Signed,
            _ if outcome(SubmissionOutcome::Accepted) => SendStatus::AwaitingConfirmation,
            _ if outcome(SubmissionOutcome::Uncertain) => SendStatus::Uncertain,
            _ => SendStatus::Rejected,
        };
        let next = if status.is_some_and(|status| status != TransactionStatus::Pending) {
            SendNextStep::Done
        } else if !signed {
            SendNextStep::Sign
        } else if artifact
            .attempts
            .iter()
            .any(|attempt| attempt.outcome == SubmissionOutcome::Accepted)
        {
            SendNextStep::Done
        } else if submitted {
            SendNextStep::Rebroadcast
        } else {
            SendNextStep::Broadcast
        };
        let can_rebroadcast = signed
            && submitted
            && transaction
                .as_ref()
                .is_some_and(|record| record.actions.rebroadcast_unavailable_reason.is_none());
        // Only an interrupted new ICP neuron is rebuilt: its funding is on
        // chain, and repair completes the steps that follow it.
        let can_repair = signed
            && submitted
            && status != Some(TransactionStatus::Confirmed)
            && artifact.staking.as_ref().is_some_and(|intent| {
                intent.chain_id == Chain::Icp
                    && intent.action == crate::staking::StakingAction::Stake
            });
        let can_recheck = submitted
            && artifact.staking.is_some()
            && status.is_none_or(|status| status == TransactionStatus::Pending);
        Self {
            artifact,
            transaction,
            status: shown,
            next,
            can_rebroadcast,
            can_repair,
            can_recheck,
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// Resolve owned edits and persist their review with the prepared transaction.
    pub async fn build_owned_send(
        &self,
        input: super::send_review::SendReviewInput,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            let review = this.review_owned_send(input).await?;
            // This operation completes the review itself; no unused confirmation remains.
            this.send_reviews.lock().await.remove(&review.id);
            // The quote already cut its fee to the gas asset's precision.
            let network_fee = review
                .preview
                .as_ref()
                .map(|preview| preview.estimated_network_fee.clone());
            let total = super::owned_send::send_total(
                review
                    .request
                    .chain_id
                    .pays_own_fee(review.request.contract_address.as_deref()),
                &review.request.amount_str,
                network_fee.as_deref(),
            );
            let advisories = SendArtifactReview {
                network_fee: network_fee.map(|amount| NetworkFee {
                    amount,
                    bound: FeeBound::Estimate,
                    value: None,
                }),
                total,
                ..SendArtifactReview::of_transfer(
                    review.warnings,
                    review.recipient_warnings,
                    review.requires_self_send_confirmation,
                )
            };
            this.build_send_with_review(review.request, Some(advisories))
                .await
        })
        .await
    }

    pub async fn list_sends(&self) -> Result<Vec<SendArtifact>, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            let db = this.bound_database().await?;
            let stored =
                tokio::task::spawn_blocking(move || crate::wallet_db::send_list(&db)).await??;
            Ok(stored.into_iter().map(|s| s.view).collect())
        })
        .await
    }

    pub async fn inspect_send(&self, id: String) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            Ok(this.load_send_artifact(id).await?.view)
        })
        .await
    }

    /// Where a staged transaction stands and what may be done with it now,
    /// from its stored artifact and its history record read together.
    pub async fn send_progress(&self, id: String) -> Result<SendProgress, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            let artifact = this.load_send_artifact(id.clone()).await?.view;
            let transaction = this.transaction(id).await?;
            Ok(SendProgress::of(artifact, transaction))
        })
        .await
    }

    /// The caller confirms a fingerprint, never supplies replacement transaction fields.
    /// `password` opens the artifact's wallet; `registration_password` the
    /// wallet that registers a Bitcoin stake on Babylon Genesis
    /// ([`crate::staking::StakingRequest::registration_wallet_id`]), where
    /// that wallet has one, and nothing else.
    #[uniffi::method(default(registration_password = None))]
    pub async fn sign_send(
        &self,
        id: String,
        review_digest: String,
        password: Option<String>,
        registration_password: Option<String>,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            let password = password.map(Zeroizing::new);
            let registration_password = registration_password.map(Zeroizing::new);
            let mut stored = this.load_send_artifact(id).await?;
            if stored.view.stage != SendStage::Prepared
                || stored.view.review_digest != review_digest
            {
                return Err(crate::error::SpectraBridgeError::failure(
                    "Transaction already signed or review does not match; inspect it again",
                ));
            }
            let chain = stored.view.chain_id;
            super::send_execution::send_chain_for(
                &this.app_state().await,
                &stored.view.wallet_id,
                chain,
            )?;
            let stake = matches!(
                stored.prepared,
                PreparedPayload::Babylon(crate::staking::babylon::PreparedBabylon::Stake(_))
            );
            if registration_password.is_some() && !stake {
                return Err(SpectraBridgeError::invalid(
                    "Only a Bitcoin stake signs with a registering wallet",
                ));
            }
            let signer = this
                .resolve_send_identity(
                    chain,
                    &stored.view.wallet_id,
                    password.as_ref().map(|p| p.as_str()),
                )
                .await?;
            if crate::send::flow::normalize_address(chain, &stored.view.sender)
                != signer.from_address
            {
                return Err(SpectraBridgeError::failure(
                    "Signer changed; build and review again",
                ));
            }
            let _guard = this.lock_sender(chain, &signer.from_address).await?;
            if stored.view.staking.is_some() {
                this.validate_staking_protocol_state(&stored).await?;
                if chain == crate::registry::Chain::Icp {
                    this.validate_icp_staking_signer_state(&stored, &signer)
                        .await?;
                }
            } else {
                this.validate_prepared_protocol_state(chain, &stored)
                    .await?;
            }
            // What the transaction consumes, read from the reviewed artifact
            // before anything is signed: a payload that cannot say refuses.
            let reservations = stored.reservations()?;
            let submission = match &stored.prepared {
                PreparedPayload::ZcashShielded(p) => {
                    this.sign_zcash_shielded(&stored, p, password.as_ref().map(|p| p.as_str()))
                        .await?
                }
                PreparedPayload::LitecoinMweb(p) => {
                    this.sign_litecoin_mweb(&stored, p, password.as_ref().map(|p| p.as_str()))
                        .await?
                }
                PreparedPayload::Evm(p) => {
                    let key = Zeroizing::new(hex::decode(signer.private_key_hex.as_str())?);
                    let raw = p.sign(&key)?;
                    use sha3::Digest;
                    crate::send::payload::PreparedSubmission {
                        payload: crate::send::payload::SignedPayload::Hex(format!(
                            "0x{}",
                            hex::encode(&raw)
                        )),
                        transaction_hash: Some(format!(
                            "0x{}",
                            hex::encode(sha3::Keccak256::digest(&raw))
                        )),
                        nonce: Some(p.nonce),
                    }
                }
                PreparedPayload::Babylon(_) => {
                    this.sign_babylon_staking(
                        &stored,
                        &signer,
                        registration_password.as_ref().map(|p| p.as_str()),
                    )
                    .await?
                }
                _ => this.sign_staged_protocol(chain, &stored, &signer).await?,
            };
            stored.view.stage = SendStage::Signed;
            stored.view.signed_payload = Some(submission.payload.to_string());
            stored.view.transaction_hash = submission.transaction_hash.clone();
            stored.submission = Some(submission);
            stored.signed_digest = stored.submission_digest()?;
            stored.view.revision += 1;
            this.release_expired_reservations(&stored, &reservations)
                .await?;
            this.save_send_artifact(&stored, &reservations).await?;
            Ok(stored.view)
        })
        .await
    }

    /// Actual configured destinations, in the order the service will use them.
    pub async fn send_endpoints(
        &self,
        chain: crate::registry::Chain,
    ) -> Result<Vec<String>, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            Ok(this
                .endpoints_for(chain, &[EndpointCapability::Broadcast])
                .await?
                .as_ref()
                .clone())
        })
        .await
    }

    pub async fn broadcast_send(
        &self,
        id: String,
        endpoints: Vec<String>,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            let service = this.clone();
            tokio::spawn(async move { service.broadcast_send_owned(id, endpoints).await }).await?
        })
        .await
    }
}

impl WalletService {
    pub async fn build_send(
        &self,
        request: crate::send::SendExecutionRequest,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            this.build_send_with_review(request, None).await
        })
        .await
    }
}

impl WalletService {
    pub(super) async fn load_send_artifact(
        &self,
        id: String,
    ) -> Result<StoredSend, SpectraBridgeError> {
        let db = self.bound_database().await?;
        Ok(tokio::task::spawn_blocking(move || crate::wallet_db::send_load(&db, &id)).await??)
    }
    /// Store a newly prepared artifact and return what a front end reviews.
    pub(super) async fn save_prepared_send(
        &self,
        new: crate::send::stages::NewArtifact,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let state = self.app_state().await;
        let fee_asset = new.request.chain_id.fee_holding_template();
        let stored = StoredSend::prepared(new, |fee| {
            super::valuation::display_value_of(&state, &fee_asset, fee)
        })?;
        self.save_send_artifact(&stored, &[]).await?;
        Ok(stored.view)
    }

    /// Free what an expired signed transaction still reserves of what
    /// `stored` is about to: its sequence, nonce or inputs. A transaction
    /// the network can no longer include consumes nothing, and one that was
    /// included moved the counter on, so `stored`, built on what the network
    /// holds now, does not ask for the same resource. A holder that has not
    /// expired, or whose expiry cannot be read, keeps its reservation, and
    /// storing `stored` is then refused.
    async fn release_expired_reservations(
        &self,
        stored: &StoredSend,
        reservations: &[crate::send::reservation::Reservation],
    ) -> Result<(), SpectraBridgeError> {
        if reservations.is_empty() {
            return Ok(());
        }
        let chain = stored.view.chain_id;
        let resources: Vec<String> = reservations.iter().map(|r| r.key(chain)).collect();
        let db = self.bound_database().await?;
        let id = stored.view.id.clone();
        let holders = {
            let db = db.clone();
            tokio::task::spawn_blocking(move || {
                crate::wallet_db::send_reservation_holders(&db, &resources, &id)
            })
            .await??
        };
        for holder in holders {
            if holder.submission.is_none()
                || !self
                    .signed_send_expired(holder.view.chain_id, &holder)
                    .await
                    .unwrap_or(false)
            {
                continue;
            }
            let _writer = self.state_writer.lock().await;
            let db = db.clone();
            tokio::task::spawn_blocking(move || {
                crate::wallet_db::send_release_reservations(&db, &holder.view.id)
            })
            .await??;
        }
        Ok(())
    }

    pub(super) async fn save_send_artifact(
        &self,
        stored: &StoredSend,
        reservations: &[crate::send::reservation::Reservation],
    ) -> Result<(), SpectraBridgeError> {
        let _writer = self.state_writer.lock().await;
        let state = self.app_state().await;
        super::send_execution::send_chain_for(
            &state,
            &stored.view.wallet_id,
            stored.view.chain_id,
        )?;
        let db = self.bound_database().await?;
        let stored = stored.clone();
        let reservations = reservations.to_vec();
        tokio::task::spawn_blocking(move || {
            crate::wallet_db::send_save(&db, &stored, &reservations)
        })
        .await??;
        Ok(())
    }
    async fn broadcast_send_owned(
        &self,
        id: String,
        endpoints: Vec<String>,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let initial = self.load_send_artifact(id.clone()).await?;
        let chain = initial.view.chain_id;
        let _guard = self.lock_sender(chain, &initial.view.sender).await?;
        let mut stored = self.load_send_artifact(id).await?;
        let submission = stored.submission.clone().ok_or_else(|| {
            SpectraBridgeError::failure("Transaction must be signed before broadcasting")
        })?;
        if endpoints.is_empty() {
            return Err(SpectraBridgeError::failure(
                "Select at least one broadcast endpoint",
            ));
        }
        let chain = stored.view.chain_id;
        let icp_staking = matches!(&stored.prepared, PreparedPayload::IcpStaking(_));
        // A shielded transaction goes to the lightwalletd servers the wallet
        // scans with.
        let shielded = matches!(&stored.prepared, PreparedPayload::ZcashShielded(_));
        // The endpoints configured to take it, whether or not their networks
        // are checked yet: each one chosen is checked below.
        let (api, required) = if stored.view.staking.is_some()
            && chain.staking_model() == Some(crate::registry::StakingModel::Neuron)
        {
            (
                Some(EndpointApi::IcpReplica),
                &[EndpointCapability::Staking, EndpointCapability::Broadcast][..],
            )
        } else if shielded {
            (
                Some(EndpointApi::Lightwalletd),
                &[EndpointCapability::Broadcast][..],
            )
        } else {
            (None, &[EndpointCapability::Broadcast][..])
        };
        let configured: Vec<String> = match api {
            Some(api) => self.configured_api_endpoints(chain, api, required).await,
            None => self
                .configured_chain_endpoints(chain, required)
                .await
                .into_iter()
                .map(|endpoint| endpoint.url)
                .collect(),
        };
        let mut unique = std::collections::HashSet::new();
        // Validate every destination before submitting to any of them.
        for endpoint in &endpoints {
            if !configured.contains(endpoint) || !unique.insert(endpoint) {
                return Err(SpectraBridgeError::failure(
                    "Select distinct configured broadcast endpoints",
                ));
            }
            if shielded {
                let server = crate::api::endpoint::Endpoint {
                    api: EndpointApi::Lightwalletd,
                    url: endpoint.clone(),
                };
                self.network_checks.admit(chain, vec![server]).await?;
            } else if !icp_staking {
                self.validate_broadcast_endpoint(chain, endpoint).await?;
            }
        }
        if !stored.view.attempts.is_empty()
            && matches!(&stored.prepared, PreparedPayload::Substrate(_))
        {
            let record = self.history_record(&stored.view.id).await?.ok_or_else(|| {
                SpectraBridgeError::failure("Missing journaled submission record")
            })?;
            if record.status != TransactionStatus::Pending {
                return Err(SpectraBridgeError::failure(
                    "Substrate operation is already final; do not rebroadcast",
                ));
            }
            let hash = submission
                .transaction_hash
                .as_deref()
                .ok_or_else(|| SpectraBridgeError::failure("Missing committed extrinsic hash"))?;
            if let Some(outcome) = self
                .poll_substrate_artifact(chain, &stored.view.id, hash)
                .await?
            {
                self.apply_polled_pending_statuses(
                    chain,
                    vec![crate::store::ResolvedPendingStatus {
                        id: record.id.clone(),
                        status: crate::store::wallet_domain::TransactionStatus::executed(
                            outcome.succeeded,
                        ),
                        confirmations: None,
                        receipt_block_number: Some(
                            i64::try_from(outcome.block_number)
                                .map_err(SpectraBridgeError::failure)?,
                        ),
                        evm_receipt_cost: None,
                    }],
                    Some(vec![record]),
                )
                .await?;
                return Err(SpectraBridgeError::failure(if outcome.succeeded {
                    "Transaction is already confirmed"
                } else {
                    "Transaction execution failed; do not rebroadcast"
                }));
            }
            stored = self.load_send_artifact(stored.view.id.clone()).await?;
        }
        // An expired local signature may already have executed. Read the exact
        // committed hash before rejecting expiry or resubmitting saved bytes.
        // An absent result is still pending; failed reads never claim a refund.
        // A Bitcoin stake's transaction never expires, and Bitcoin takes the
        // same bytes again as the one transaction they are.
        if !stored.view.attempts.is_empty()
            && !icp_staking
            && !matches!(&stored.prepared, PreparedPayload::Babylon(_))
            && (stored.view.staking.is_some() && chain != Chain::Polkadot
                || matches!(
                    &stored.prepared,
                    PreparedPayload::Ton { .. }
                        | PreparedPayload::Aptos(_)
                        | PreparedPayload::Algorand(_)
                        | PreparedPayload::Filecoin(_)
                        | PreparedPayload::Starknet(_)
                        | PreparedPayload::Hedera(_)
                        | PreparedPayload::Near { .. }
                        | PreparedPayload::NearFunctionCall(_)
                        | PreparedPayload::NearDeleteKey(_)
                ))
        {
            let crate::registry::PendingStatusPoll::TransactionStatus(api) =
                chain.pending_status_poll()
            else {
                return Err(SpectraBridgeError::failure(
                    "Missing exact transaction status reader",
                ));
            };
            let record = self.history_record(&stored.view.id).await?.ok_or_else(|| {
                SpectraBridgeError::failure("Missing journaled submission record")
            })?;
            match self
                .fetch_pending_transaction_status(chain, api, &record)
                .await?
            {
                crate::api::transaction_status::TransactionStatus::Pending => {}
                crate::api::transaction_status::TransactionStatus::Confirmed {
                    succeeded,
                    block,
                } => {
                    self.apply_polled_pending_statuses(
                        chain,
                        vec![crate::store::ResolvedPendingStatus {
                            id: record.id.clone(),
                            status: crate::store::wallet_domain::TransactionStatus::executed(
                                succeeded,
                            ),
                            confirmations: None,
                            receipt_block_number: block
                                .map(i64::try_from)
                                .transpose()
                                .map_err(SpectraBridgeError::failure)?,
                            evm_receipt_cost: None,
                        }],
                        Some(vec![record]),
                    )
                    .await?;
                    return Err(SpectraBridgeError::failure(if succeeded {
                        "Transaction is already confirmed"
                    } else {
                        "Transaction execution failed; do not rebroadcast"
                    }));
                }
            }
        }
        if let PreparedPayload::Substrate(transaction) = &stored.prepared {
            for endpoint in &endpoints {
                transaction
                    .validate_for_submission(
                        &SubstrateClient::new(Arc::new(vec![endpoint.clone()])),
                        chain,
                    )
                    .await?;
            }
        } else {
            self.validate_signed_expiry(chain, &stored).await?;
        }
        // NEAR bytes do not cap the gas price. Pending retries must still fit
        // the reviewed budget and current spendable balance after checking the
        // original transaction's execution result and reference block above.
        if stored.view.attempts.is_empty()
            || matches!(
                &stored.prepared,
                PreparedPayload::Near { .. }
                    | PreparedPayload::NearFunctionCall(_)
                    | PreparedPayload::NearDeleteKey(_)
            )
        {
            if stored.view.staking.is_some() {
                self.validate_staking_protocol_state(&stored).await?;
            } else {
                self.validate_prepared_protocol_state(chain, &stored)
                    .await?;
            }
        }
        stored.view.selected_endpoints = endpoints.clone();
        stored.view.revision += 1;
        self.save_send_artifact(&stored, &[]).await?;
        let existing = self.history_record(&stored.view.id).await?;
        let mut history = match existing {
            Some(record) => {
                if record.status == TransactionStatus::Confirmed {
                    return Err(SpectraBridgeError::failure(
                        "Transaction is already confirmed",
                    ));
                }
                record
            }
            None => {
                self.begin_send_record(chain, &stored.request, &stored.view.sender)
                    .await?
            }
        };
        history.id = stored.view.id.clone();
        if let Some(intent) = &stored.view.staking {
            history.kind = intent.action.transaction_kind();
        }
        match &stored.view.operation {
            Some(crate::send::stages::WalletOperation::RevokeApproval { .. }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::RevokeApproval;
            }
            Some(crate::send::stages::WalletOperation::DeleteAccessKey { .. }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::DeleteAccessKey;
            }
            Some(crate::send::stages::WalletOperation::MergeCoins { .. }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::MergeCoins;
            }
            Some(crate::send::stages::WalletOperation::CloseTokenAccounts { .. }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::CloseTokenAccounts;
            }
            Some(crate::send::stages::WalletOperation::RefundTokenStorage { .. }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::RefundTokenStorage;
            }
            Some(crate::send::stages::WalletOperation::TrustAsset { .. }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::TrustAsset;
            }
            Some(crate::send::stages::WalletOperation::RemoveTrustLine { .. }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::RemoveTrustLine;
            }
            // A transfer like any other, of an asset that is one token: an
            // EVM indexer's row for it has this identity, and replaces this
            // one. An inscription's row stays beside the indexer's row of
            // the coin the transaction moves. A Cardano NFT's is the native
            // asset's own, as any token send's.
            Some(crate::send::stages::WalletOperation::TransferNft {
                contract,
                standard,
                token_id,
                collection,
                ..
            }) if chain.is_evm() || *standard == crate::registry::NftStandard::Ordinals => {
                history.deployment_id = Some(crate::catalog::tokens::nft_deployment_id(
                    chain, *standard, contract, token_id,
                ));
                history.asset_display_name =
                    crate::catalog::tokens::nft_display_name(collection, token_id);
                history.symbol = stored.view.symbol.clone();
            }
            Some(crate::send::stages::WalletOperation::ShieldTransparent { .. }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::Shield;
            }
            Some(crate::send::stages::WalletOperation::ReplaceTransaction {
                cancel: true, ..
            }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::CancelSend;
            }
            Some(crate::send::stages::WalletOperation::ChildPaysForParent { .. }) => {
                history.kind = crate::store::wallet_domain::TransactionKind::SpeedUp;
            }
            Some(
                crate::send::stages::WalletOperation::CloseAccount { .. }
                | crate::send::stages::WalletOperation::ShieldedPayment { .. }
                | crate::send::stages::WalletOperation::TransferNft { .. }
                | crate::send::stages::WalletOperation::ReplaceTransaction { .. },
            )
            | None => {}
        }
        history.created_at_unix = stored.view.created_at;
        if icp_staking {
            // A repaired neuron reuses its original history identity, while the
            // reviewed management revision has new ingress request IDs.
            history.status = TransactionStatus::Pending;
            history.failure_reason = None;
            history.transaction_hash = submission.transaction_hash.clone();
        } else if history.transaction_hash.is_none() {
            history.transaction_hash = submission.transaction_hash.clone();
        }
        history.nonce = submission
            .nonce
            .map(i64::try_from)
            .transpose()
            .map_err(|_| SpectraBridgeError::failure("Nonce exceeds history range"))?;
        self.save_send_record(history.clone()).await?;
        // Every selected endpoint gets the payload at once. Each attempt is
        // saved as uncertain before anything is sent, so a crash mid-way
        // never loses the record of a submission.
        let first = stored.view.attempts.len();
        let mut submissions = Vec::with_capacity(endpoints.len());
        for endpoint in endpoints {
            let api = if icp_staking {
                Some(EndpointApi::IcpReplica)
            } else if shielded {
                Some(EndpointApi::Lightwalletd)
            } else {
                self.endpoint_api(chain, &endpoint).await
            }
            .ok_or_else(|| {
                SpectraBridgeError::failure(
                    "Endpoint does not support broadcasts on the selected network",
                )
            })?;
            stored.view.attempts.push(BroadcastAttempt {
                endpoint: endpoint.clone(),
                attempted_at: crate::store::now_unix(),
                outcome: SubmissionOutcome::Uncertain,
                transaction_hash: None,
                detail: "Submission outcome unknown; retry only this signed payload".into(),
            });
            submissions.push((api, endpoint));
        }
        stored.view.revision += 1;
        self.save_send_artifact(&stored, &[]).await?;
        let submission = &submission;
        let artifact_id = &stored.view.id;
        let results =
            futures::future::join_all(submissions.into_iter().map(|(api, endpoint)| async move {
                match &submission.payload {
                    crate::send::payload::SignedPayload::IcpStaking(calls) => {
                        self.broadcast_icp_staking_at(&endpoint, artifact_id, calls)
                            .await
                    }
                    payload => {
                        self.broadcast_at(chain, api, Arc::new(vec![endpoint]), payload)
                            .await
                    }
                }
            }))
            .await;
        for (offset, result) in results.into_iter().enumerate() {
            let attempt = &mut stored.view.attempts[first + offset];
            match result {
                Ok(hash)
                    if submission.transaction_hash.as_ref().is_none_or(|expected| {
                        // Hex ids are one id in either case.
                        if chain.is_evm() || chain.mainnet_counterpart() == Chain::Cardano {
                            expected.eq_ignore_ascii_case(&hash)
                        } else {
                            expected == &hash
                        }
                    }) =>
                {
                    attempt.outcome = SubmissionOutcome::Accepted;
                    attempt.transaction_hash = Some(hash);
                    attempt.detail =
                        "Node accepted the transaction; on-chain confirmation is pending".into();
                    if icp_staking {
                        attempt.detail = "Every ICP funding and governance step has a verified execution receipt".into();
                    }
                }
                Ok(_) => {
                    attempt.detail =
                        "Node returned a different transaction identifier; submission is uncertain"
                            .into();
                }
                Err(error) => {
                    attempt.detail = error.to_string();
                }
            }
            let (level, message) = if attempt.outcome == SubmissionOutcome::Accepted {
                (
                    crate::service::DiagnosticLogLevel::Info,
                    format!("Broadcast accepted by {}.", attempt.endpoint),
                )
            } else {
                (
                    crate::service::DiagnosticLogLevel::Warning,
                    format!(
                        "Broadcast to {} uncertain: {}",
                        attempt.endpoint, attempt.detail
                    ),
                )
            };
            self.record_event(
                level,
                "Broadcast",
                message,
                Some(chain),
                submission.transaction_hash.clone(),
            )
            .await;
        }
        stored.view.revision += 1;
        self.save_send_artifact(&stored, &[]).await?;
        if let Some(accepted) = stored
            .view
            .attempts
            .get(first..)
            .unwrap_or_default()
            .iter()
            .find(|a| a.outcome == SubmissionOutcome::Accepted)
        {
            history.transaction_hash = accepted.transaction_hash.clone();
            history.failure_reason = None;
            if icp_staking {
                history.status = TransactionStatus::Confirmed;
            }
            let replacement = history.transaction_hash.clone();
            self.save_send_record(history).await?;
            if let (
                Some(crate::send::stages::WalletOperation::ReplaceTransaction { replaced, .. }),
                Some(replacement),
            ) = (&stored.view.operation, replacement)
            {
                self.mark_replaced(&stored.view.wallet_id, chain, replaced, replacement)
                    .await?;
            }
        }
        Ok(stored.view)
    }
}

impl WalletService {
    async fn build_send_with_review(
        &self,
        mut request: crate::send::SendExecutionRequest,
        review: Option<SendArtifactReview>,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        request.zeroize_sensitive_fields();
        request.password = None;
        let chain = request.chain_id;
        request.memo = request
            .memo
            .as_ref()
            .map(|memo| memo.validated(chain))
            .transpose()?;
        super::send_execution::validate_execution_amount(chain, &request)?;
        let state = self.app_state().await;
        if let Some(contract) = &request.contract_address {
            let normalized =
                crate::catalog::tokens::normalize_token_identifier(Some(contract.clone()), chain);
            let tracked = state.token_preferences.iter().find(|p| {
                p.token.chain_id == chain
                    && crate::catalog::tokens::normalize_token_identifier(
                        Some(p.token.contract.clone()),
                        chain,
                    ) == normalized
            });
            let standard = crate::catalog::tokens::resolve_token_standard(
                chain,
                tracked
                    .and_then(|p| p.token.token_standard)
                    .or(request.token_standard),
                contract,
            )?;
            if request
                .token_standard
                .is_some_and(|requested| requested != standard)
            {
                return Err(SpectraBridgeError::invalid(
                    "requested token protocol differs from tracked deployment",
                ));
            }
            request.contract_address = Some(crate::catalog::tokens::validate_protocol_identifier(
                chain, standard, contract,
            )?);
            if !chain.sends_token_standard(standard) {
                return Err(SpectraBridgeError::refused(
                    "Sending %@ tokens is not supported on %@.",
                    [standard.to_string(), chain.chain_display_name().to_string()],
                ));
            }
            request.token_standard = Some(standard);
        }
        super::send_execution::send_chain_for(&state, &request.wallet_id, chain)?;
        let wallet = state
            .wallets
            .iter()
            .find(|w| w.id == request.wallet_id)
            .ok_or_else(|| SpectraBridgeError::failure("Wallet removed"))?;
        let sender = wallet
            .address_on(chain)
            .ok_or_else(|| SpectraBridgeError::failure("Wallet has no address on this network"))?
            .to_string();
        // Every recipient passes the network's address rule, the further
        // ones too: a stage's script parser reads forms the rule refuses,
        // as a P2SH address on a network that no longer pays one.
        if std::iter::once(&request.to_address)
            .chain(request.additional_payments.iter().map(|p| &p.address))
            .any(|address| !crate::send::flow::is_valid_send_address(chain, address.clone()))
        {
            return Err(SpectraBridgeError::failure(
                "Invalid destination for selected network",
            ));
        }
        if chain.is_evm() {
            // Two recipients nothing comes back from: the zero address,
            // which no key signs for, and a token's own contract, which has
            // no way to pay the token out again.
            // In the form the network signs: an XDC address is also
            // written with an `xdc` prefix.
            let normal = |address: &str| crate::send::flow::normalize_address(chain, address);
            let to = normal(&request.to_address);
            if to
                .trim_start_matches("0x")
                .bytes()
                .all(|digit| digit == b'0')
            {
                return Err(SpectraBridgeError::refused(
                    "The zero address belongs to no one: what is sent to it is destroyed.",
                    [] as [&str; 0],
                ));
            }
            if request
                .contract_address
                .as_deref()
                .is_some_and(|contract| normal(contract) == to)
            {
                return Err(SpectraBridgeError::refused(
                    "The recipient is the token's own contract, which cannot send the token back.",
                    [] as [&str; 0],
                ));
            }
        }
        let prepared = if chain.is_evm() {
            let endpoints = self
                .endpoints_for(chain, &[EndpointCapability::Fee])
                .await?;
            let mut overrides = request
                .evm_overrides
                .clone()
                .unwrap_or_default()
                .resolve(chain)?;
            if overrides.nonce.is_none() {
                overrides.nonce = Some(self.next_send_nonce(chain, &sender).await?);
            }
            let token_decimals = match &request.contract_address {
                Some(contract) => {
                    let decimals = u32::from(
                        self.token_decimals(chain, contract, MetadataRead::Fresh)
                            .await?,
                    );
                    if request.token_decimals.is_some_and(|d| d != decimals) {
                        return Err(SpectraBridgeError::failure(
                            "Token decimals do not match the selected network",
                        ));
                    }
                    request.token_decimals = Some(decimals);
                    Some(decimals)
                }
                None => None,
            };
            let crate::send::evm::TransferCall { to, value, data } =
                crate::send::evm::transfer_call(
                    chain,
                    &request.to_address,
                    &request.amount_str,
                    request.contract_address.as_deref().zip(token_decimals),
                )?;
            PreparedPayload::Evm(
                crate::api::http::race(&endpoints, |endpoint| {
                    let sender = &sender;
                    let to = &to;
                    let data = &data;
                    let overrides = &overrides;
                    async move {
                        crate::send::evm::prepare_transfer(
                            &EvmClient::new(Arc::new(vec![endpoint]), chain.evm_chain_id()?),
                            sender,
                            to,
                            value,
                            data,
                            overrides,
                        )
                        .await
                    }
                })
                .await?,
            )
        } else {
            self.prepare_staged_protocol(chain, &mut request, &sender)
                .await?
        };
        if let PreparedPayload::Evm(transaction) = &prepared {
            let budget = transaction.maximum_fee_wei()?;
            if let Some(reviewed) = &request.fee_amount {
                let reviewed =
                    crate::send::payload::fee_units(reviewed, u32::from(chain.native_decimals()))?;
                if budget > u128::from(reviewed) {
                    return Err(crate::send::error::SendError::invalid(
                        "Network fee changed; build and review again",
                    )
                    .into());
                }
            }
            self.validate_evm_funds(chain, &sender, transaction).await?;
        }
        let signing_payload_hex = hex::encode(match &prepared {
            PreparedPayload::Evm(p) => p.signing_payload()?,
            PreparedPayload::Icp(p) => hex::decode(&p.argument_hex)?,
            PreparedPayload::Substrate(p) => p.signing_payload()?,
            PreparedPayload::Solana(p) => p.message.clone(),
            PreparedPayload::Tron(p) => p.raw.clone(),
            PreparedPayload::Aptos(p) => p.message.clone(),
            PreparedPayload::Algorand(p) => p.bytes_to_sign(),
            PreparedPayload::Vechain(p) => p.unsigned()?,
            PreparedPayload::Sui(p) => {
                let mut bytes = vec![0, 0, 0];
                bytes.extend(&p.bytes);
                bytes
            }
            _ => Vec::new(),
        });
        let mut review = match review {
            Some(review) => review,
            None => self.staged_send_review(&request).await?,
        };
        review.adopt_transfer_terms(prepared.transfer_terms(request.token_decimals));
        // A stage that prices its own payload writes that fee back into the
        // request, and it is the one the review states: the quote's figure
        // was read earlier, from another answer, and the digest a signature
        // approves has to bind what the transaction pays.
        if let (Some(shown), Some(priced)) = (&mut review.network_fee, &request.fee_amount)
            && shown.amount != *priced
        {
            shown.amount = priced.clone();
            shown.value = None;
            review.total = super::owned_send::send_total(
                chain.pays_own_fee(request.contract_address.as_deref()),
                &request.amount_str,
                Some(priced),
            );
        }
        if let PreparedPayload::AccountTransfer(transfer) = &prepared {
            // An account transfer's fee is the prepared one, and what leaves
            // the wallet every payment and that fee. A rune's send pays its
            // recipient the rune and the least output that carries it.
            let decimals = u32::from(chain.native_decimals());
            review.network_fee = Some(NetworkFee {
                amount: crate::amount::decimal::from_units(u128::from(transfer.fee), decimals),
                bound: FeeBound::Exact,
                value: None,
            });
            match (&request.contract_address, request.token_decimals) {
                (Some(_), Some(places)) => {
                    let sent = crate::amount::decimal::from_units(
                        crate::amount::input::parse_raw_amount(&request.amount_str, places)?,
                        places,
                    );
                    let carried = transfer.outputs.first().map_or(0, |(_, value)| *value);
                    review.adopt_transfer_terms(Some(crate::send::stages::AssetTransferTerms {
                        debited: sent.clone(),
                        received: sent,
                        fee: "0".into(),
                        hook_program: None,
                        carried_native: Some(crate::amount::decimal::from_units(
                            u128::from(carried),
                            decimals,
                        )),
                        recipient_registration: None,
                    }));
                }
                _ => {
                    let paid = transfer
                        .outputs
                        .iter()
                        .take(1 + request.additional_payments.len())
                        .try_fold(u128::from(transfer.fee), |sum, (_, value)| {
                            sum.checked_add(u128::from(*value))
                        })
                        .ok_or_else(|| SpectraBridgeError::invalid("payment total overflow"))?;
                    review.total = Some(crate::amount::decimal::from_units(paid, decimals));
                }
            }
        }
        if let PreparedPayload::Monero(transaction) = &prepared {
            // A Monero send's fee is the prepared one, and what leaves the
            // wallet every payment and that fee.
            let decimals = u32::from(chain.native_decimals());
            review.network_fee = Some(NetworkFee {
                amount: crate::amount::decimal::from_units(u128::from(transaction.fee), decimals),
                bound: FeeBound::Exact,
                value: None,
            });
            let paid = transaction
                .payments
                .iter()
                .fold(u128::from(transaction.fee), |sum, payment| {
                    sum + u128::from(payment.amount)
                });
            review.total = Some(crate::amount::decimal::from_units(paid, decimals));
        }
        self.save_prepared_send(crate::send::stages::NewArtifact {
            sender,
            asset: request
                .contract_address
                .clone()
                .unwrap_or_else(|| chain.coin_symbol().into()),
            symbol: super::send_records::send_asset_names(
                &state,
                chain,
                request.contract_address.as_deref(),
            )
            .0,
            staking: None,
            operation: None,
            review,
            signing_payload_hex,
            request,
            prepared,
        })
        .await
    }
}

impl WalletService {
    async fn validate_evm_fee_budget(
        &self,
        chain: Chain,
        transaction: &crate::send::evm::PreparedEvmTransaction,
    ) -> Result<(), SpectraBridgeError> {
        let fees = EvmClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Fee])
                .await?,
            chain.evm_chain_id()?,
        );
        let fresh_extra = fees
            .fetch_rollup_fee(&transaction.signing_payload()?, transaction.gas_limit)
            .await?;
        if fresh_extra > transaction.additional_fee_wei {
            return Err(crate::send::error::SendError::invalid(
                "Network fee changed; build and review again",
            )
            .into());
        }
        Ok(())
    }

    pub(super) async fn validate_evm_funds(
        &self,
        chain: Chain,
        sender: &str,
        transaction: &crate::send::evm::PreparedEvmTransaction,
    ) -> Result<(), SpectraBridgeError> {
        use crate::send::error::SendError;
        let client = EvmClient::new(
            self.endpoints_for(chain, &[EndpointCapability::Balance])
                .await?,
            chain.evm_chain_id()?,
        );
        let balance: u128 = client
            .fetch_balance(sender)
            .await?
            .balance_wei
            .parse()
            .map_err(|_| SendError::invalid("invalid EVM balance"))?;
        let needed = transaction
            .value_wei
            .checked_add(transaction.maximum_fee_wei()?)
            .ok_or_else(|| SendError::invalid("EVM amount plus fee overflow"))?;
        if balance < needed {
            return Err(SendError::insufficient_funds().into());
        }
        // Inspect the transaction's actual transfer, including a calldata override.
        // Other contract calls are simulated by eth_estimateGas and still need native gas.
        if transaction
            .data
            .starts_with(&crate::api::evm_json_rpc::SEL_TRANSFER)
        {
            if transaction.data.len() != 68
                || transaction.data[36..52].iter().any(|byte| *byte != 0)
            {
                return Err(SendError::invalid(
                    "ERC-20 transfer amount exceeds u128 or calldata is malformed",
                )
                .into());
            }
            let amount =
                u128::from_be_bytes(transaction.data[52..68].try_into().expect("ERC-20 amount"));
            let client = EvmClient::new(
                self.endpoints_for(chain, &[EndpointCapability::TokenBalance])
                    .await?,
                chain.evm_chain_id()?,
            );
            if client
                .fetch_erc20_balance_of(&transaction.to, sender)
                .await?
                < amount
            {
                return Err(SendError::insufficient_funds().into());
            }
        }
        Ok(())
    }
}
