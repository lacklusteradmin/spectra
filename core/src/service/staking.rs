//! Staking queries use committed transport settings, refreshed for every call.
use super::*;
use crate::api::endpoint::EndpointApi;
use crate::registry::StakingModel;
use crate::send::stages::{PreparedPayload, SendArtifact, SendArtifactReview, StoredSend};
use crate::staking::{StakingPosition, StakingRequest, StakingValidator};
use crate::store::wallet_domain::TransactionStatus;

#[uniffi::export(async_runtime = "tokio")]
impl WalletService {
    /// Read positions owned by this wallet. Extra pool identifiers extend discovery;
    /// every returned position still has to prove the wallet's authority.
    pub async fn fetch_staking_positions(
        &self,
        wallet_id: String,
        chain_id: Chain,
        targets: Vec<String>,
        password: Option<String>,
    ) -> Result<Vec<StakingPosition>, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let owner = this.staking_owner(&wallet_id, chain_id).await?;
            let mut known = this.stored_staking_targets(&wallet_id, chain_id).await?;
            known.extend(targets);
            known.sort();
            known.dedup();
            if known.len() > 1000 {
                return Err(SpectraBridgeError::invalid("Too many staking targets"));
            }
            // A neuron is read with the wallet's own key.
            let identity = if staking_model(chain_id)? == StakingModel::Neuron {
                let password = password.map(zeroize::Zeroizing::new);
                Some(
                    this.resolve_send_identity(
                        chain_id,
                        &wallet_id,
                        password.as_deref().map(String::as_str),
                    )
                    .await?,
                )
            } else {
                None
            };
            this.owned_staking_positions(&wallet_id, chain_id, &owner, identity.as_ref(), &known)
                .await
        })
        .await
    }

    /// Persist a reviewed staking transaction. Sign and broadcast use the same
    /// durable operations as transfers; no password enters the artifact.
    pub async fn build_staking(
        &self,
        mut request: StakingRequest,
        password: Option<String>,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let chain = request.chain_id;
            let owner = this.staking_owner(&request.wallet_id, chain).await?;
            let model = staking_model(chain)?;
            if request.lockup_seconds.is_some() && model != StakingModel::Neuron {
                return Err(SpectraBridgeError::invalid(
                    "Dissolve delay applies only to ICP neurons",
                ));
            }
            if request.registration_wallet_id.is_some()
                && chain.staking_registration_chain().is_none()
            {
                return Err(SpectraBridgeError::invalid(
                    "Only a Bitcoin stake names a registering wallet",
                ));
            }
            if request.action == crate::staking::StakingAction::DelegateVote
                && model != StakingModel::StakeKey
            {
                return Err(SpectraBridgeError::invalid(
                    "Only a Cardano stake key delegates a vote",
                ));
            }
            for value in [
                &request.validator_id,
                &request.position_id,
                &request.amount,
                &request.registration_wallet_id,
            ] {
                if value
                    .as_ref()
                    .is_some_and(|s| s.is_empty() || s.trim() != s)
                {
                    return Err(SpectraBridgeError::invalid(
                        "Staking identifiers and amounts must be nonempty and canonical",
                    ));
                }
            }
            let password = password.map(zeroize::Zeroizing::new);
            let identity = this
                .resolve_send_identity(
                    chain,
                    &request.wallet_id,
                    password.as_deref().map(String::as_str),
                )
                .await?;
            if identity.from_address != owner {
                return Err(SpectraBridgeError::invalid(
                    "Staking owner differs from signing identity",
                ));
            }
            let mut resolved_amount = request.amount.clone();
            if resolved_amount.is_none()
                && !matches!(model, StakingModel::StakeKey | StakingModel::BtcDelegation)
            {
                let targets = this
                    .stored_staking_targets(&request.wallet_id, chain)
                    .await?;
                let positions = this
                    .owned_staking_positions(
                        &request.wallet_id,
                        chain,
                        &owner,
                        Some(&identity),
                        &targets,
                    )
                    .await?;
                let position = positions
                    .iter()
                    .find(|p| Some(&p.id) == request.position_id.as_ref())
                    .ok_or_else(|| {
                        SpectraBridgeError::invalid("Select an owned staking position")
                    })?;
                let units = match request.action {
                    crate::staking::StakingAction::Unstake => &position.staked_amount_smallest_unit,
                    crate::staking::StakingAction::Withdraw => {
                        &position.withdrawable_amount_smallest_unit
                    }
                    crate::staking::StakingAction::ClaimRewards => position
                        .claimable_rewards_smallest_unit
                        .as_ref()
                        .ok_or_else(|| {
                            SpectraBridgeError::invalid("Claimable rewards are unavailable")
                        })?,
                    _ => return Err(SpectraBridgeError::invalid("Staking amount is required")),
                };
                resolved_amount = Some(
                    crate::amount::decimal::from_unit_digits(
                        units,
                        u32::from(chain.native_decimals()),
                    )
                    .ok_or_else(|| {
                        SpectraBridgeError::invalid("Invalid staking position amount")
                    })?,
                );
                if model == StakingModel::Delegation {
                    request.amount = resolved_amount.clone();
                }
            }
            let prepared = match model {
                StakingModel::Delegation => {
                    this.prepare_account_staking(
                        &request,
                        &owner,
                        identity.public_key_hex.as_deref(),
                    )
                    .await?
                }
                StakingModel::NominationPool => {
                    this.prepare_substrate_staking(&request, &owner).await?
                }
                StakingModel::Neuron => this.prepare_icp_staking(&request, &identity).await?,
                StakingModel::StakeKey => {
                    let (prepared, lovelace) =
                        this.prepare_cardano_staking(&request, &owner).await?;
                    resolved_amount = Some(crate::amount::decimal::from_units(
                        u128::from(lovelace),
                        u32::from(chain.native_decimals()),
                    ));
                    prepared
                }
                StakingModel::BtcDelegation => {
                    let (prepared, sats) = this
                        .prepare_babylon_staking(&request, &owner, &identity)
                        .await?;
                    resolved_amount = Some(crate::amount::decimal::from_units(
                        u128::from(sats),
                        u32::from(chain.native_decimals()),
                    ));
                    prepared
                }
            };
            let recipient = match (&prepared, request.action) {
                (PreparedPayload::IcpStaking(p), crate::staking::StakingAction::Stake) => {
                    p.funding.as_ref().map(|funding| funding.recipient.clone())
                }
                (
                    _,
                    crate::staking::StakingAction::Stake
                    | crate::staking::StakingAction::DelegateVote,
                ) => request.validator_id.clone(),
                _ => request.position_id.clone(),
            }
            .unwrap_or_else(|| owner.clone());
            let amount = resolved_amount
                .ok_or_else(|| SpectraBridgeError::invalid("Staking amount is required"))?;
            let (review, network_fee) = staking_review(&prepared, &request)?;
            let send_request = crate::send::SendExecutionRequest {
                wallet_id: request.wallet_id.clone(),
                chain_id: chain,
                to_address: recipient.clone(),
                amount_str: amount.clone(),
                password: None,
                contract_address: None,
                token_standard: None,
                token_decimals: None,
                fee_amount: None,
                evm_overrides: None,
                fee_rate_svb: None,
                fee_sat: None,
                gas_budget: None,
                memo: None,
                coins: Vec::new(),
                additional_payments: Vec::new(),
            };
            let signing_payload = match &prepared {
                PreparedPayload::Solana(p) => p.message.clone(),
                PreparedPayload::Aptos(p) => p.message.clone(),
                PreparedPayload::Sui(p) => {
                    let mut bytes = vec![0, 0, 0];
                    bytes.extend(&p.bytes);
                    bytes
                }
                PreparedPayload::Substrate(p) => p.signing_payload()?,
                PreparedPayload::NearFunctionCall(p) => p.message.clone(),
                PreparedPayload::IcpStaking(p) => serde_json::to_vec(&p.calls)?,
                _ => Vec::new(),
            };
            this.save_prepared_send(crate::send::stages::NewArtifact {
                sender: owner,
                asset: chain.coin_symbol().into(),
                symbol: chain.coin_symbol().into(),
                staking: Some(request),
                operation: None,
                review: SendArtifactReview {
                    network_fee: Some(network_fee),
                    staking: Some(review),
                    ..SendArtifactReview::default()
                },
                signing_payload_hex: hex::encode(signing_payload),
                request: send_request,
                prepared,
            })
            .await
        })
        .await
    }

    /// What `action` on `chain_id` delegates to: its validators or pools,
    /// or for a vote, its DReps.
    pub async fn fetch_staking_validators(
        &self,
        chain_id: crate::registry::Chain,
        action: crate::staking::StakingAction,
    ) -> Result<Vec<StakingValidator>, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move { this.staking_validators(chain_id, action).await })
            .await
    }

    pub async fn staking_broadcast_endpoints(
        &self,
        chain_id: Chain,
    ) -> Result<Vec<String>, SpectraBridgeError> {
        match staking_model(chain_id)? {
            StakingModel::Neuron => {
                self.api_endpoints(
                    chain_id,
                    EndpointApi::IcpReplica,
                    &[EndpointCapability::Staking, EndpointCapability::Broadcast],
                )
                .await
            }
            // Every Bitcoin stake's transaction goes to Bitcoin; a
            // registration goes to Babylon Genesis on its own.
            StakingModel::Delegation
            | StakingModel::NominationPool
            | StakingModel::StakeKey
            | StakingModel::BtcDelegation => self.send_endpoints(chain_id).await,
        }
    }

    /// Repair an interrupted, funded ICP neuron and persist a new review of
    /// management steps. This operation never constructs another funding call.
    pub async fn repair_staking(
        &self,
        id: String,
        password: Option<String>,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(
            async move { this.repair_icp_staking_owned(id, password).await },
        )
        .await
    }

    /// Check execution, authorizing only a fresh IC read_state request when
    /// required. This operation never signs or broadcasts a funding command.
    pub async fn recheck_staking(
        &self,
        id: String,
        password: Option<String>,
    ) -> Result<SendArtifact, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let stored = this.load_send_artifact(id.clone()).await?;
            if stored.view.staking.is_none() || stored.view.attempts.is_empty() {
                return Err(SpectraBridgeError::invalid(
                    "Staking operation has not been submitted",
                ));
            }
            let chain = stored.view.chain_id;
            let record = this.history_record(&id).await?.ok_or_else(|| {
                SpectraBridgeError::invalid("Missing journaled staking operation")
            })?;
            if record.status != TransactionStatus::Pending {
                return Ok(stored.view);
            }
            let status = match staking_model(chain)? {
                StakingModel::Neuron => {
                    let password = password.map(zeroize::Zeroizing::new);
                    let identity = this
                        .resolve_send_identity(
                            chain,
                            &stored.view.wallet_id,
                            password.as_deref().map(String::as_str),
                        )
                        .await?;
                    let key = crate::send::keys::Secp256k1Key::from_hex(&identity.private_key_hex)?;
                    this.icp_staking_receipts(&stored, Some(&key)).await?
                }
                StakingModel::NominationPool => {
                    let hash = record.transaction_hash.as_deref().ok_or_else(|| {
                        SpectraBridgeError::invalid("Missing staking transaction hash")
                    })?;
                    this.poll_substrate_artifact(chain, &id, hash)
                        .await?
                        .map(|outcome| {
                            crate::api::transaction_status::TransactionStatus::Confirmed {
                                succeeded: outcome.succeeded,
                                block: Some(outcome.block_number),
                            }
                        })
                        .unwrap_or(crate::api::transaction_status::TransactionStatus::Pending)
                }
                StakingModel::Delegation | StakingModel::StakeKey => {
                    let api = chain.default_api().ok_or_else(|| {
                        SpectraBridgeError::invalid("Missing staking verification API")
                    })?;
                    this.fetch_pending_transaction_status(chain, api, &record)
                        .await?
                }
                StakingModel::BtcDelegation => {
                    let hash = record.transaction_hash.as_deref().ok_or_else(|| {
                        SpectraBridgeError::invalid("Missing staking transaction hash")
                    })?;
                    let status = this
                        .utxo_client(chain, &[EndpointCapability::Verification])
                        .await?
                        .fetch_tx_status(hash)
                        .await?;
                    if status.confirmed {
                        crate::api::transaction_status::TransactionStatus::Confirmed {
                            succeeded: true,
                            block: status.block_height,
                        }
                    } else {
                        crate::api::transaction_status::TransactionStatus::Pending
                    }
                }
            };
            if let crate::api::transaction_status::TransactionStatus::Confirmed {
                succeeded,
                block,
            } = status
            {
                this.apply_polled_pending_statuses(
                    chain,
                    vec![crate::store::ResolvedPendingStatus {
                        id: id.clone(),
                        status: crate::store::wallet_domain::TransactionStatus::executed(succeeded),
                        confirmations: None,
                        receipt_block_number: block
                            .map(i64::try_from)
                            .transpose()
                            .map_err(SpectraBridgeError::invalid)?,
                        evm_receipt_cost: None,
                    }],
                    Some(vec![record]),
                )
                .await?;
            }
            Ok(this.load_send_artifact(id).await?.view)
        })
        .await
    }
}
impl WalletService {
    /// The address of the wallet staking on `chain`, which must be its own.
    pub(super) async fn staking_owner(
        &self,
        wallet_id: &str,
        chain: Chain,
    ) -> Result<String, SpectraBridgeError> {
        let (_, wallet_chain, owner) = self
            .action_wallet(
                wallet_id,
                WalletAction::Stake,
                "Staking is unavailable for this network",
            )
            .await?;
        if wallet_chain != chain {
            return Err(SpectraBridgeError::invalid(
                "Staking wallet is on another network",
            ));
        }
        Ok(owner)
    }

    /// What `action` on `chain` delegates to, from the staking endpoints a
    /// query uses: a vote goes to a DRep, anything else to a validator.
    pub(super) async fn staking_validators(
        &self,
        chain: Chain,
        action: crate::staking::StakingAction,
    ) -> Result<Vec<StakingValidator>, SpectraBridgeError> {
        let endpoints = self.staking_endpoints(chain).await?;
        if action == crate::staking::StakingAction::DelegateVote {
            return crate::staking::fetch_vote_delegates(chain, endpoints)
                .await
                .ok_or_else(|| {
                    SpectraBridgeError::invalid("Only a Cardano stake key delegates a vote")
                })?
                .map_err(Into::into);
        }
        crate::staking::fetch_validators(chain, endpoints)
            .await
            .ok_or_else(|| {
                SpectraBridgeError::refused("%@ does not stake.", [chain.chain_display_name()])
            })?
            .map_err(Into::into)
    }

    /// The positions `owner` holds on `chain`, as the network reports them.
    /// A neuron is read with the wallet's key, so ICP needs its `identity`.
    async fn owned_staking_positions(
        &self,
        wallet_id: &str,
        chain: Chain,
        owner: &str,
        identity: Option<&super::send_identity::ResolvedSendIdentity>,
        targets: &[String],
    ) -> Result<Vec<StakingPosition>, SpectraBridgeError> {
        match staking_model(chain)? {
            StakingModel::Delegation => {
                self.fetch_account_staking_positions(chain, owner, targets)
                    .await
            }
            StakingModel::NominationPool => self.fetch_substrate_staking_positions(owner).await,
            StakingModel::Neuron => {
                let identity = identity.ok_or_else(|| {
                    SpectraBridgeError::invalid("A neuron is read with the wallet's key")
                })?;
                self.fetch_icp_staking_positions(identity).await
            }
            StakingModel::StakeKey => self.fetch_cardano_staking_positions(chain, owner).await,
            StakingModel::BtcDelegation => {
                self.fetch_babylon_staking_positions(wallet_id, chain, owner, targets)
                    .await
            }
        }
    }

    async fn stored_staking_targets(
        &self,
        wallet_id: &str,
        chain: Chain,
    ) -> Result<Vec<String>, SpectraBridgeError> {
        let db = self.bound_database().await?;
        Ok(
            tokio::task::spawn_blocking(move || crate::wallet_db::send_list(&db))
                .await??
                .into_iter()
                .filter(|s| s.view.wallet_id == wallet_id && s.view.chain_id == chain)
                .filter_map(|s| {
                    // A Bitcoin stake is named by its staking transaction,
                    // once signed.
                    if let PreparedPayload::Babylon(
                        crate::staking::babylon::PreparedBabylon::Stake(stake),
                    ) = &s.prepared
                    {
                        return s
                            .submission
                            .as_ref()
                            .and_then(|_| stake.staking_txid().ok())
                            .map(|txid| txid.to_string());
                    }
                    s.view.staking.and_then(|r| {
                        if chain.names_positions_by_pool() {
                            r.validator_id.or(r.position_id)
                        } else {
                            r.validator_id
                        }
                    })
                })
                .collect(),
        )
    }

    pub(super) async fn validate_staking_protocol_state(
        &self,
        stored: &StoredSend,
    ) -> Result<(), SpectraBridgeError> {
        match staking_model(stored.view.chain_id)? {
            StakingModel::Delegation => self.validate_account_staking_state(stored).await,
            StakingModel::NominationPool => self.validate_substrate_staking_state(stored).await,
            StakingModel::Neuron => self.validate_icp_staking_state(stored).await,
            StakingModel::StakeKey => self.validate_cardano_staking_state(stored).await,
            StakingModel::BtcDelegation => self.validate_babylon_staking_state(stored).await,
        }
    }

    /// Inspect the same effective configuration used for the next query.
    pub async fn staking_endpoints(
        &self,
        chain: crate::registry::Chain,
    ) -> Result<Vec<String>, SpectraBridgeError> {
        let Some(model) = chain.staking_model() else {
            return Err(SpectraBridgeError::refused(
                "%@ does not stake.",
                [chain.chain_display_name()],
            ));
        };
        let endpoints = if model == StakingModel::Neuron {
            self.api_endpoints(
                chain,
                EndpointApi::IcpReplica,
                &[EndpointCapability::Staking],
            )
            .await?
        } else if let Some(registration) = chain.staking_registration_chain() {
            self.api_endpoints(
                registration,
                EndpointApi::CosmosRest,
                &[EndpointCapability::Staking],
            )
            .await?
        } else {
            let api = chain
                .default_api()
                .ok_or_else(|| SpectraBridgeError::invalid("Missing staking API"))?;
            self.chain_endpoints(chain, &[EndpointCapability::Staking])
                .await?
                .into_iter()
                .filter(|endpoint| endpoint.api == api)
                .map(|endpoint| endpoint.url)
                .collect()
        };
        if endpoints.is_empty() {
            return Err(SpectraBridgeError::failure(
                "No staking endpoints configured",
            ));
        }
        Ok(endpoints)
    }
}

/// How `chain` stakes, or a refusal for a network Spectra does not stake on.
fn staking_model(chain: Chain) -> Result<StakingModel, SpectraBridgeError> {
    chain
        .staking_model()
        .ok_or_else(|| SpectraBridgeError::invalid("Staking is unavailable for this network"))
}

/// What a staking action's review says, and the fee it pays: the prepared
/// payload's, at most its budget where the network charges what it uses.
fn staking_review(
    prepared: &PreparedPayload,
    request: &StakingRequest,
) -> Result<
    (
        crate::staking::StakingReview,
        crate::send::stages::NetworkFee,
    ),
    SpectraBridgeError,
> {
    use crate::send::stages::FeeBound::{AtMost, Exact};
    let invalid = || SpectraBridgeError::invalid("Missing reviewed staking network fee");
    let (fee, bound, rent) = match prepared {
        PreparedPayload::Solana(p) => (
            u128::from(p.network_fee.ok_or_else(invalid)?),
            Exact,
            p.stake_rent.map(u128::from),
        ),
        PreparedPayload::Sui(p) => (u128::from(p.gas_budget), AtMost, None),
        PreparedPayload::Aptos(p) => (
            u128::from(p.gas_price)
                .checked_mul(u128::from(p.max_gas))
                .ok_or_else(invalid)?,
            AtMost,
            None,
        ),
        PreparedPayload::NearFunctionCall(p) => (p.fee_budget, AtMost, None),
        PreparedPayload::Substrate(p) => (p.fee, AtMost, None),
        PreparedPayload::IcpStaking(p) => (u128::from(p.fee), Exact, None),
        // A stake key's registration deposit, which deregistering refunds.
        PreparedPayload::Cardano(p) => (
            u128::from(p.fee),
            Exact,
            p.staking
                .iter()
                .flat_map(|staking| &staking.certificates)
                .find_map(|certificate| match certificate {
                    crate::send::cardano::CardanoCertificate::Register { deposit } => {
                        Some(u128::from(*deposit))
                    }
                    _ => None,
                }),
        ),
        PreparedPayload::Babylon(p) => (u128::from(p.network_fee()), Exact, None),
        _ => return Err(invalid()),
    };
    let decimals = u32::from(request.chain_id.native_decimals());
    let neuron = request.chain_id.staking_model() == Some(StakingModel::Neuron);
    let review = crate::staking::StakingReview {
        fee_is_deducted_from_amount: neuron
            && request.action == crate::staking::StakingAction::Withdraw,
        funding_already_completed: false,
        refundable_deposit: rent
            .filter(|r| *r > 0)
            .map(|r| crate::amount::decimal::from_units(r, decimals)),
        lockup_seconds: request.lockup_seconds,
        reward_payout_is_delayed: neuron
            && request.action == crate::staking::StakingAction::ClaimRewards,
        bitcoin_stake: match prepared {
            PreparedPayload::Babylon(crate::staking::babylon::PreparedBabylon::Stake(stake)) => {
                Some(stake.review_terms())
            }
            _ => None,
        },
    };
    Ok((
        review,
        crate::send::stages::NetworkFee::of_units(request.chain_id, fee, bound),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn staking_reads_latest_owned_settings_and_preserves_explicit_overrides() {
        let path = std::env::temp_dir().join(format!("staking-{}.db", crate::store::new_id()));
        let service = WalletService::new_catalog().unwrap();
        service.opened(path.to_string_lossy().into()).await.unwrap();
        for url in ["http://127.0.0.1:13001", "http://127.0.0.1:13002"] {
            service
                .apply_state_command(StateCommand::SetAppSetting {
                    update: crate::store::state::AppSettingUpdate::AddCustomEndpoint {
                        capabilities: crate::api::endpoint::endpoint_capability_options(
                            crate::registry::Chain::Solana,
                            EndpointApi::SolanaJsonRpc,
                        ),
                        chain_id: crate::registry::Chain::Solana,
                        api: crate::api::endpoint::EndpointApi::SolanaJsonRpc,
                        endpoint: url.into(),
                    },
                })
                .await
                .unwrap();
            assert_eq!(
                service
                    .configured_chain_endpoints(
                        crate::registry::Chain::Solana,
                        &[EndpointCapability::Staking],
                    )
                    .await[0]
                    .url,
                url
            );
        }
        for chain in [Chain::Litecoin, Chain::SolanaDevnet] {
            assert!(
                service
                    .fetch_staking_validators(chain, crate::staking::StakingAction::Stake)
                    .await
                    .is_err()
            );
        }
        let explicit = WalletService::new_catalog().unwrap();
        explicit
            .opened(path.to_string_lossy().into())
            .await
            .unwrap();
        explicit
            .use_only_endpoints(
                crate::registry::Chain::Solana,
                vec!["http://127.0.0.1:13003".into()],
            )
            .await
            .unwrap();
        assert_eq!(
            explicit
                .configured_chain_endpoints(
                    crate::registry::Chain::Solana,
                    &[EndpointCapability::Staking],
                )
                .await
                .into_iter()
                .map(|endpoint| endpoint.url)
                .collect::<Vec<_>>(),
            vec!["http://127.0.0.1:13003"]
        );
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn validators_come_from_the_configured_node_with_its_minimum_delegation() {
        use wiremock::matchers::{body_partial_json, method};
        use wiremock::{Mock, MockServer, ResponseTemplate};
        let server = MockServer::start().await;
        for (rpc, result) in [
            (
                "getVoteAccounts",
                serde_json::json!({"current":[{
                    "votePubkey":"Validator11111111111111111111111111111111",
                    "activatedStake":1000,"commission":5
                }],"delinquent":[]}),
            ),
            (
                "getStakeMinimumDelegation",
                serde_json::json!({"context":{"slot":100},"value":1_500_000_000u64}),
            ),
            (
                "getGenesisHash",
                serde_json::json!(Chain::Solana.solana_genesis_hash().unwrap()),
            ),
        ] {
            Mock::given(method("POST"))
                .and(body_partial_json(serde_json::json!({"method": rpc})))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_json(serde_json::json!({"jsonrpc":"2.0","id":1,"result":result})),
                )
                .expect(1)
                .mount(&server)
                .await;
        }
        let path = std::env::temp_dir().join(format!("staking-{}.db", crate::store::new_id()));
        let service = WalletService::new_catalog().unwrap();
        service.opened(path.to_string_lossy().into()).await.unwrap();
        service
            .apply_state_command(StateCommand::SetAppSetting {
                update: crate::store::state::AppSettingUpdate::AddCustomEndpoint {
                    capabilities: crate::api::endpoint::endpoint_capability_options(
                        Chain::Solana,
                        EndpointApi::SolanaJsonRpc,
                    ),
                    chain_id: Chain::Solana,
                    api: crate::api::endpoint::EndpointApi::SolanaJsonRpc,
                    endpoint: server.uri(),
                },
            })
            .await
            .unwrap();
        service
            .apply_state_command(StateCommand::SetAppSetting {
                update: crate::store::state::AppSettingUpdate::CustomEndpointsOnly {
                    chain_id: Chain::Solana,
                    value: true,
                },
            })
            .await
            .unwrap();
        let validators = service
            .fetch_staking_validators(Chain::Solana, crate::staking::StakingAction::Stake)
            .await
            .unwrap();
        assert_eq!(validators.len(), 1);
        assert_eq!(
            validators[0].min_delegation_smallest_unit.as_deref(),
            Some("1500000000")
        );
        let _ = std::fs::remove_file(path);
    }
}
