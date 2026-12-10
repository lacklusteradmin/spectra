//! Short-lived, single-use confirmation of owned send inputs and their quote.
//! Restart invalidates a review; it never resumes a send without a new user action.
use super::*;

#[derive(Debug, Clone, serde::Serialize, uniffi::Record)]
pub struct SendReviewInput {
    pub wallet_id: String,
    pub holding_key: String,
    pub amount: String,
    pub destination: String,
    pub overrides: Option<crate::send::ethereum::EvmSendOverridesInput>,
    /// The XRP destination tag, Stellar memo or TON comment for the
    /// recipient, or a Bitcoin send's `OP_RETURN` text.
    #[uniffi(default = None)]
    pub memo: Option<crate::send::payment_memo::PaymentMemo>,
    /// What the send takes beside its recipient and amount, where the
    /// network offers it: Bitcoin's fee rate, coins and further recipients,
    /// Monero's fee priority and further recipients.
    #[uniffi(default = None)]
    pub options: Option<crate::send::SendOptions>,
}
#[derive(Debug, Clone, serde::Serialize)]
pub struct OwnedSendReview {
    pub id: String,
    pub request: crate::send::SendExecutionRequest,
    pub preview: Option<crate::send::preview_types::SendPreview>,
    pub warnings: Vec<crate::send::flow::HighRiskSendWarning>,
    pub recipient_warnings: Vec<crate::send::flow::EvmRecipientPreflightWarning>,
    pub requires_self_send_confirmation: bool,
    pub requires_wallet_password: bool,
}
pub(crate) struct ReviewedSend {
    input: String,
    request: crate::send::SendExecutionRequest,
    sender: String,
    created: std::time::Instant,
}
impl ReviewedSend {
    fn validate_input(&self, input: &SendReviewInput) -> Result<(), SpectraBridgeError> {
        if self.created.elapsed().as_secs() >= 120 {
            return Err(SpectraBridgeError::failure(
                "Send review expired; review the transaction again",
            ));
        }
        if self.input != serde_json::to_string(input)? {
            return Err(SpectraBridgeError::failure(
                "Send inputs changed; review the transaction again",
            ));
        }
        Ok(())
    }
}
impl WalletService {
    pub async fn review_owned_send(
        &self,
        input: SendReviewInput,
    ) -> Result<OwnedSendReview, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            if input.overrides.as_ref().is_some_and(|o| {
                o.gas_limit.is_some() || o.calldata_hex.is_some() || o.access_list_json.is_some()
            }) {
                return Err(SpectraBridgeError::failure(
                    "Owned send review supports fee and nonce edits only",
                ));
            }
            let mut quote = this
                .quote_owned_send(
                    input.wallet_id.clone(),
                    input.holding_key.clone(),
                    input.amount.clone(),
                    input.destination.clone(),
                    input.overrides.clone(),
                )
                .await?;
            quote.request.memo = input
                .memo
                .as_ref()
                .map(|memo| memo.validated(quote.request.chain_id))
                .transpose()?;
            if let Some(options) = input.options.as_ref().filter(|options| !options.is_empty()) {
                options.apply(&mut quote.request)?;
            }
            if let Some(crate::send::preview_types::SendPreview {
                estimated_network_fee,
                terms: crate::send::preview_types::SendFeeTerms::Evm { terms },
                ..
            }) = &quote.preview
            {
                let fees = quote
                    .request
                    .evm_overrides
                    .get_or_insert_with(Default::default);
                fees.nonce = Some(terms.nonce);
                fees.gas_limit = Some(terms.gas_limit);
                fees.custom_fees = Some(crate::send::ethereum::EvmCustomFeeConfiguration {
                    max_fee_per_gas_gwei: terms.max_fee_per_gas_gwei.clone(),
                    max_priority_fee_per_gas_gwei: terms.max_priority_fee_per_gas_gwei.clone(),
                });
                quote.request.fee_amount = Some(estimated_network_fee.clone());
            }
            let chain = quote.request.chain_id;
            let resolved = this
                .verify_send_destination(
                    quote.request.chain_id,
                    input.destination.clone(),
                    quote.request.to_address.clone(),
                )
                .await?;
            let amount = crate::amount::decimal::canonical(&input.amount)
                .ok_or_else(|| SpectraBridgeError::failure("Invalid amount"))?;
            let warnings = this
                .high_risk_send_reasons(
                    input.wallet_id.clone(),
                    input.holding_key.clone(),
                    amount,
                    resolved.address.clone(),
                    input.destination.clone(),
                    resolved.used_ens,
                )
                .await;
            let recipient_warnings = this
                .evm_recipient_preflight(
                    input.wallet_id.clone(),
                    input.holding_key.clone(),
                    resolved.address.clone(),
                )
                .await;
            let requires_self_send_confirmation =
                this.is_own_address(chain, &resolved.address).await?;
            let warnings = super::send_preflight::without_new_address_for_self_send(
                warnings,
                requires_self_send_confirmation,
            );
            let state = this.app_state().await;
            let wallet = state
                .wallets
                .iter()
                .find(|w| w.id == input.wallet_id)
                .ok_or_else(|| SpectraBridgeError::failure("Wallet removed"))?;
            super::send_execution::send_chain_for(&state, &input.wallet_id, chain)?;
            let sender = wallet
                .address_on(chain)
                .ok_or_else(|| SpectraBridgeError::failure("Wallet has no sending address"))?
                .to_owned();
            let requires_wallet_password = wallet.signing.requires_password();
            let id = hex::encode(rand::random::<[u8; 32]>());
            let mut reviews = this.send_reviews.lock().await;
            reviews.retain(|_, r| r.created.elapsed().as_secs() < 120);
            if reviews.len() >= 32 {
                return Err(SpectraBridgeError::failure("Too many pending send reviews"));
            }
            reviews.insert(
                id.clone(),
                ReviewedSend {
                    input: serde_json::to_string(&input)?,
                    request: quote.request.clone(),
                    sender,
                    created: std::time::Instant::now(),
                },
            );
            Ok(OwnedSendReview {
                id,
                request: quote.request,
                preview: quote.preview,
                warnings,
                recipient_warnings,
                requires_self_send_confirmation,
                requires_wallet_password,
            })
        })
        .await
    }

    /// The explicit confirmation action consumes the review before any signing.
    /// A failed/uncertain send cannot reuse that confirmation.
    pub async fn execute_owned_send(
        &self,
        review_id: String,
        input: SendReviewInput,
        password: Option<String>,
    ) -> Result<crate::send::SendExecutionResult, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let this = &this;
            let mut reviewed = this
                .send_reviews
                .lock()
                .await
                .remove(&review_id)
                .ok_or_else(|| {
                    SpectraBridgeError::failure(
                        "Send review missing or already consumed; review again",
                    )
                })?;
            reviewed.validate_input(&input)?;
            let state = this.app_state().await;
            let chain = reviewed.request.chain_id;
            super::send_execution::send_chain_for(&state, &input.wallet_id, chain)?;
            let wallet = state
                .wallets
                .iter()
                .find(|w| w.id == input.wallet_id)
                .ok_or_else(|| SpectraBridgeError::failure("Wallet removed"))?;
            if wallet.address_on(chain) != Some(reviewed.sender.as_str())
                || !wallet
                    .holdings
                    .iter()
                    .any(|h| h.deployment_id() == input.holding_key && h.chain_id == chain)
            {
                return Err(SpectraBridgeError::failure(
                    "Sending identity changed; review again",
                ));
            }
            let automatic_nonce = input.overrides.as_ref().and_then(|o| o.nonce).is_none();
            let preflight = this
                .send_submit_preflight(
                    input.wallet_id,
                    input.holding_key,
                    reviewed.request.to_address.clone(),
                    input.amount,
                )
                .await?;
            if preflight.token_contract_address != reviewed.request.contract_address
                || preflight.token_decimals != reviewed.request.token_decimals
            {
                return Err(SpectraBridgeError::failure(
                    "Token identity changed; review again",
                ));
            }
            this.verify_send_destination(
                reviewed.request.chain_id,
                input.destination,
                reviewed.request.to_address.clone(),
            )
            .await?;
            reviewed.request.password = password;
            this.execute_confirmed_send(reviewed.request, reviewed.sender, automatic_nonce)
                .await
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input() -> SendReviewInput {
        SendReviewInput {
            wallet_id: "w".into(),
            holding_key: "ethereum:native".into(),
            amount: "1.000000000000000001".into(),
            destination: format!("0x{}", "11".repeat(20)),
            overrides: None,
            memo: None,
            options: None,
        }
    }
    fn reviewed(input: &SendReviewInput) -> ReviewedSend {
        ReviewedSend {
            input: serde_json::to_string(input).unwrap(),
            sender: format!("0x{}", "22".repeat(20)),
            created: std::time::Instant::now(),
            request: crate::send::SendExecutionRequest {
                token_standard: None,
                chain_id: crate::registry::Chain::Ethereum,
                wallet_id: input.wallet_id.clone(),
                password: None,
                to_address: input.destination.clone(),
                amount_str: input.amount.clone(),
                contract_address: None,
                token_decimals: None,
                fee_rate_svb: None,
                fee_sat: None,
                gas_budget: None,
                fee_amount: None,
                evm_overrides: None,
                memo: None,
                coins: Vec::new(),
                additional_payments: Vec::new(),
                fee_priority: None,
            },
        }
    }
    #[test]
    fn confirmation_binds_every_edit_including_sub_float_precision() {
        let original = input();
        let r = reviewed(&original);
        assert!(r.validate_input(&original).is_ok());
        for modified in [
            SendReviewInput {
                wallet_id: "other".into(),
                ..original.clone()
            },
            SendReviewInput {
                holding_key: "ethereum-sepolia:native".into(),
                ..original.clone()
            },
            SendReviewInput {
                amount: "1.000000000000000002".into(),
                ..original.clone()
            },
            SendReviewInput {
                destination: format!("0x{}", "33".repeat(20)),
                ..original.clone()
            },
            SendReviewInput {
                overrides: Some(crate::send::ethereum::EvmSendOverridesInput {
                    nonce: Some(7),
                    ..Default::default()
                }),
                ..original.clone()
            },
        ] {
            assert!(r.validate_input(&modified).is_err());
        }
        let mut expired = reviewed(&original);
        expired.created -= std::time::Duration::from_secs(121);
        assert!(
            expired
                .validate_input(&original)
                .unwrap_err()
                .to_string()
                .contains("expired")
        );
    }
    #[tokio::test]
    async fn tampered_confirmations_are_consumed_and_restart_requires_review() {
        let service = WalletService::new(vec![]).unwrap();
        let original = input();
        service
            .send_reviews
            .lock()
            .await
            .insert("review".into(), reviewed(&original));
        let modified = SendReviewInput {
            amount: "2".into(),
            ..original.clone()
        };
        let error = service
            .execute_owned_send("review".into(), modified, None)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("inputs changed"));
        let error = service
            .execute_owned_send("review".into(), original.clone(), None)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("already consumed"));
        let reopened = WalletService::new(vec![]).unwrap();
        assert!(
            reopened
                .execute_owned_send("review".into(), original, None)
                .await
                .unwrap_err()
                .to_string()
                .contains("review missing")
        );
    }
    #[tokio::test]
    async fn reviewed_quote_signs_once_and_stale_nonce_never_broadcasts() {
        for password in [None, Some("sealed-test-password")] {
            use crate::secrets::{backends::InMemorySecretStore, wallet::store_seed_phrase};
            use crate::store::state::WalletState;
            use serde_json::{Value, json};
            use sha3::Digest;
            use std::sync::atomic::{AtomicU64, Ordering};
            use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
            let server = MockServer::start().await;
            let nonce = Arc::new(AtomicU64::new(7));
            let observed_nonce = nonce.clone();
            Mock::given(any())
                .respond_with(move |r: &Request| {
                    let body: Value = r.body_json().unwrap();
                    let result = match body["method"].as_str().unwrap() {
                        "eth_chainId" => json!("0x1"),
                        "eth_getTransactionCount" => {
                            json!(format!("0x{:x}", observed_nonce.load(Ordering::SeqCst)))
                        }
                        "eth_getBalance" => json!("0x8ac7230489e80000"),
                        "eth_estimateGas" => json!("0x5208"),
                        "eth_getCode" => json!("0x"),
                        "eth_feeHistory" => {
                            json!({"baseFeePerGas":["0x3b9aca00"], "reward":[["0x77359400"]]})
                        }
                        "eth_sendRawTransaction" => {
                            let raw = body["params"][0].as_str().unwrap();
                            json!(format!(
                                "0x{}",
                                hex::encode(sha3::Keccak256::digest(
                                    hex::decode(&raw[2..]).unwrap()
                                ))
                            ))
                        }
                        other => panic!("Unexpected RPC {other}"),
                    };
                    ResponseTemplate::new(200)
                        .set_body_json(json!({"jsonrpc":"2.0", "id":body["id"], "result":result}))
                })
                .mount(&server)
                .await;
            let service = WalletService::serving(vec![ChainEndpoints {
                capabilities: EndpointCapability::ALL.to_vec(),
                chain_id: crate::registry::Chain::Ethereum,
                endpoints: vec![server.uri()],
            }])
            .unwrap();
            let database = crate::test_support::temp_path("send-review.sqlite");
            service
                .opened(database.to_string_lossy().into())
                .await
                .unwrap();
            let secrets = Arc::new(InMemorySecretStore::new());
            service.set_secret_store(secrets.clone());
            let mut wallet = WalletState::single_address(
                "w",
                "W",
                crate::registry::Chain::Ethereum,
                "0x9858EfFD232B4033E47d90003D41EC34EcaEda94",
                Some("m/44'/60'/0'/0/0".into()),
                false,
            );
            let mut holding = crate::registry::Chain::Ethereum.native_holding_template();
            holding.amount = "10".into();
            wallet.holdings.push(holding);
            wallet.signing = crate::store::state::WalletSigning::SeedPhrase {
                password_protected: password.is_some(),
            };
            service.upsert_wallet(wallet).await.unwrap();
            store_seed_phrase(&*secrets, "w", "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about", &Default::default(), password).unwrap();
            let input = input();
            if password.is_some() {
                for supplied in [None, Some("wrong-password".into())] {
                    let review = service.review_owned_send(input.clone()).await.unwrap();
                    assert!(review.requires_wallet_password);
                    let error = service
                        .execute_owned_send(review.id, input.clone(), supplied)
                        .await
                        .unwrap_err();
                    assert!(error.to_string().contains("password"), "{error}");
                }
                assert!(service.transactions().await.unwrap().is_empty());
                assert!(
                    !server
                        .received_requests()
                        .await
                        .unwrap()
                        .iter()
                        .any(|r| r.body_json::<Value>().unwrap()["method"]
                            == "eth_sendRawTransaction")
                );
            }
            let review = service.review_owned_send(input.clone()).await.unwrap();
            assert_eq!(review.requires_wallet_password, password.is_some());
            let pinned = review.request.evm_overrides.clone().unwrap();
            assert_eq!(pinned.nonce, Some(7));
            let sent = service
                .execute_owned_send(
                    review.id.clone(),
                    input.clone(),
                    password.map(str::to_owned),
                )
                .await
                .unwrap();
            assert_eq!(sent.evm.as_ref().unwrap().nonce, 7);
            // The broadcast is recorded as the wallet's pending send of the
            // reviewed amount, exactly, to the reviewed destination.
            let records = service.transactions().await.unwrap();
            assert_eq!(records.len(), 1);
            let record = &records[0];
            assert_eq!(
                (
                    record.wallet_id.as_deref(),
                    record.chain_id,
                    record.kind,
                    record.status,
                ),
                (
                    Some("w"),
                    crate::registry::Chain::Ethereum,
                    crate::store::wallet_domain::TransactionKind::Send,
                    crate::store::wallet_domain::TransactionStatus::Pending,
                )
            );
            assert_eq!(record.amount, input.amount);
            assert_eq!(record.address, input.destination);
            assert_eq!(
                record.transaction_hash.as_deref(),
                Some(sent.transaction_hash.as_str())
            );
            assert_eq!(record.nonce, Some(7));
            assert!(
                service
                    .execute_owned_send(review.id, input.clone(), None)
                    .await
                    .unwrap_err()
                    .to_string()
                    .contains("already consumed")
            );
            let stale = service.review_owned_send(input.clone()).await.unwrap();
            assert_eq!(
                stale.request.evm_overrides.unwrap().nonce,
                Some(8),
                "the journal advances a stale provider's nonce"
            );
            nonce.store(9, Ordering::SeqCst);
            assert!(
                service
                    .execute_owned_send(stale.id, input, password.map(str::to_owned))
                    .await
                    .unwrap_err()
                    .to_string()
                    .contains("nonce changed")
            );
            let broadcasts = server
                .received_requests()
                .await
                .unwrap()
                .iter()
                .filter(|r| r.body_json::<Value>().unwrap()["method"] == "eth_sendRawTransaction")
                .count();
            assert_eq!(broadcasts, 1);
            assert_eq!(service.transactions().await.unwrap().len(), 1);
        }
    }
}
