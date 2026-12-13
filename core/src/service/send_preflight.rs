//! Send eligibility, asset routing and recipient warnings from owned state.
use crate::error::SpectraBridgeError;
use crate::service::WalletService;

impl WalletService {
    /// Can this send be made?
    pub async fn send_submit_preflight(
        &self,
        wallet_id: String,
        holding_key: String,
        destination_address: String,
        amount_input: String,
    ) -> Result<crate::send::SendPreflight, SpectraBridgeError> {
        let this = self.clone();
        crate::service::worker::run(async move {
            let state = this.wallet_state.read().await;
            let wallet = state.wallets.iter().find(|w| w.id == wallet_id);
            let holding = wallet.and_then(|wallet| {
                wallet
                    .holdings
                    .iter()
                    .find(|h| h.deployment_id() == holding_key)
            });
            let asset = holding
                .and_then(|holding| crate::send::SendAsset::of(holding, &state.token_preferences));
            Ok(crate::send::validate_send_preflight(
                wallet.is_some(),
                asset.as_ref(),
                holding.map_or("0", |h| h.amount.as_str()),
                &destination_address,
                &amount_input,
            )?)
        })
        .await
    }
}

/// A send to one of the user's own wallets is not to a stranger. Its review
/// asks to confirm the self-send; "a new destination with no history" beside
/// that said the opposite about the same address, so it goes.
pub(super) fn without_new_address_for_self_send(
    warnings: Vec<crate::send::flow::HighRiskSendWarning>,
    is_self_send: bool,
) -> Vec<crate::send::flow::HighRiskSendWarning> {
    if !is_self_send {
        return warnings;
    }
    warnings
        .into_iter()
        .filter(|warning| !matches!(warning, crate::send::flow::HighRiskSendWarning::NewAddress))
        .collect()
}

impl WalletService {
    /// Reasons this send looks risky, as codes the platform localizes.
    pub async fn high_risk_send_reasons(
        &self,
        wallet_id: String,
        holding_key: String,
        amount: String,
        destination_address: String,
        destination_input: String,
        used_ens_resolution: bool,
    ) -> Vec<crate::send::flow::HighRiskSendWarning> {
        let state = self.wallet_state.read().await;
        let Some(wallet) = state.wallets.iter().find(|w| w.id == wallet_id) else {
            return Vec::new();
        };
        let Some(holding) = wallet
            .holdings
            .iter()
            .find(|h| h.deployment_id() == holding_key)
        else {
            return Vec::new();
        };
        let chain_id = holding.chain_id;
        let symbol = holding.symbol.clone();
        let holding_amount = holding.amount.clone();
        let wallet_chain_id = wallet.chain_id;
        let address_book_entries: Vec<_> = state
            .address_book
            .iter()
            .map(|entry| crate::send::flow::HighRiskChainAddress {
                chain_id: entry.chain_id,
                address: entry.address.clone(),
            })
            .collect();
        drop(state);

        let tx_addresses = self.paid_addresses().await.unwrap_or_default();

        crate::send::flow::evaluate_high_risk_send_reasons(crate::send::flow::HighRiskSendRequest {
            chain_id,
            symbol,
            amount,
            holding_amount,
            destination_address,
            destination_input,
            used_ens_resolution,
            wallet_chain_id,
            address_book_entries,
            tx_addresses,
        })
    }

    /// Warnings about an EVM recipient, as codes the platform localizes.
    ///
    /// Core makes the two contract-code probes itself. They were already its
    /// own network calls — the caller made them, caught their errors, worked
    /// out which token the holding is from core's token list, and handed the
    /// three answers back for core to turn into warnings.
    pub async fn evm_recipient_preflight(
        &self,
        wallet_id: String,
        holding_key: String,
        destination_address: String,
    ) -> Vec<crate::send::flow::EvmRecipientPreflightWarning> {
        let state = self.wallet_state.read().await;
        let Some(holding) = state
            .wallets
            .iter()
            .find(|w| w.id == wallet_id)
            .and_then(|wallet| {
                wallet
                    .holdings
                    .iter()
                    .find(|h| h.deployment_id() == holding_key)
            })
        else {
            return Vec::new();
        };
        let Some(chain) = Some(holding.chain_id).filter(|chain| chain.is_evm()) else {
            return Vec::new();
        };
        let holding_symbol = holding.symbol.clone();
        let token = supported_evm_token(holding, &state.token_preferences);
        drop(state);

        // A probe that fails is `None`, not `false`: "we could not check" and
        // "it is not a contract" are different answers, and the evaluator
        // treats them differently.
        let chain_id = chain;
        let recipient_has_code = self
            .fetch_evm_has_contract_code(chain_id, destination_address)
            .await
            .ok();
        let token_has_code = match &token {
            Some((_, contract)) => self
                .fetch_evm_has_contract_code(chain_id, contract.clone())
                .await
                .ok(),
            None => None,
        };
        crate::send::flow::evm_recipient_preflight_warnings(
            crate::send::flow::EvmRecipientPreflightRequest {
                chain_id,
                holding_symbol,
                token_symbol: token.map(|(symbol, _)| symbol),
                recipient_has_code,
                token_has_code,
            },
        )
    }
}

/// The known EVM token a holding is, as `(symbol, contract)`.
///
/// `None` for a chain's own gas asset — a chain's native asset is never one of
/// its tokens — and for a token the user does not track.
fn supported_evm_token(
    holding: &crate::store::wallet_domain::AssetHolding,
    preferences: &[crate::store::wallet_domain::TokenPreferenceEntry],
) -> Option<(String, String)> {
    let chain = holding.chain_id;
    if !chain.is_evm() || holding.is_native() {
        return None;
    }
    preferences
        .iter()
        .find(|entry| entry.token.matches_holding(holding))
        .map(|entry| (entry.token.symbol.clone(), entry.token.contract.clone()))
}

impl WalletService {
    /// Direct CLI builds get the same durable advisories even without a tracked holding.
    pub(super) async fn staged_send_review(
        &self,
        request: &crate::send::SendExecutionRequest,
    ) -> Result<crate::send::stages::SendArtifactReview, SpectraBridgeError> {
        use crate::send::flow::{HighRiskChainAddress, HighRiskSendRequest};
        let chain = request.chain_id;
        let state = self.app_state().await;
        let wallet = state
            .wallets
            .iter()
            .find(|w| w.id == request.wallet_id)
            .ok_or_else(|| SpectraBridgeError::failure("Wallet removed"))?;
        let normalize_contract = |value: Option<String>| {
            crate::catalog::tokens::normalize_token_identifier(value, chain)
        };
        let holding = wallet.holdings.iter().find(|h| {
            h.chain_id == chain
                && normalize_contract(h.contract_address.clone())
                    == normalize_contract(request.contract_address.clone())
        });
        let symbol = holding.map(|h| h.symbol.clone()).unwrap_or_else(|| {
            request
                .contract_address
                .clone()
                .unwrap_or_else(|| chain.coin_symbol().into())
        });
        let warnings = crate::send::flow::evaluate_high_risk_send_reasons(HighRiskSendRequest {
            chain_id: chain,
            symbol: symbol.clone(),
            amount: crate::amount::decimal::canonical(&request.amount_str)
                .ok_or_else(|| SpectraBridgeError::failure("Invalid amount"))?,
            holding_amount: holding.map_or_else(|| "0".into(), |h| h.amount.clone()),
            destination_address: request.to_address.clone(),
            destination_input: request.to_address.clone(),
            used_ens_resolution: false,
            wallet_chain_id: wallet.chain_id,
            address_book_entries: state
                .address_book
                .iter()
                .map(|e| HighRiskChainAddress {
                    chain_id: e.chain_id,
                    address: e.address.clone(),
                })
                .collect(),
            tx_addresses: self.paid_addresses().await?,
        });
        let recipient_warnings = if chain.is_evm() {
            let recipient_has_code = self
                .fetch_evm_has_contract_code(request.chain_id, request.to_address.clone())
                .await
                .ok();
            let token_has_code = if let Some(contract) = &request.contract_address {
                self.fetch_evm_has_contract_code(request.chain_id, contract.clone())
                    .await
                    .ok()
            } else {
                None
            };
            crate::send::flow::evm_recipient_preflight_warnings(
                crate::send::flow::EvmRecipientPreflightRequest {
                    chain_id: chain,
                    holding_symbol: symbol.clone(),
                    token_symbol: request.contract_address.as_ref().map(|_| symbol),
                    recipient_has_code,
                    token_has_code,
                },
            )
        } else {
            Vec::new()
        };
        let own_address = self.is_own_address(chain, &request.to_address).await?;
        Ok(crate::send::stages::SendArtifactReview::of_transfer(
            without_new_address_for_self_send(warnings, own_address),
            recipient_warnings,
            own_address,
        ))
    }
}

impl WalletService {
    /// The addresses the user's wallets have paid: the counterparty of each
    /// stored send of a non-zero amount of the network's coin or of a token
    /// core lists.
    ///
    /// A send to none of them warns of a new address. A row the wallet did
    /// not make is no evidence of one: anyone can pay the wallet from an
    /// address that looks like one it pays; a token contract will record a
    /// zero transfer from the wallet to any address a stranger names; and a
    /// contract a stranger deploys will record a transfer of any amount
    /// from it. Counting those let a poisoned history silence the warning it
    /// exists for. A listed token moves an amount out of the wallet only on
    /// the wallet's signature or its allowance.
    async fn paid_addresses(
        &self,
    ) -> Result<Vec<crate::send::flow::HighRiskChainAddress>, SpectraBridgeError> {
        use crate::store::wallet_domain::TransactionKind;
        let listed: std::collections::HashSet<String> = self
            .wallet_state
            .read()
            .await
            .token_preferences
            .iter()
            .map(|entry| entry.token.deployment_id.clone())
            .collect();
        Ok(self
            .fetch_all_history_records()
            .await?
            .into_iter()
            .filter(|row| {
                row.kind == TransactionKind::Send
                    && !crate::amount::decimal::is_zero(&row.amount)
                    && row.deployment_id.as_ref().is_some_and(|id| {
                        listed.contains(id)
                            || crate::catalog::tokens::deployment_id_for(row.chain_id, None)
                                .as_ref()
                                == Some(id)
                    })
            })
            .map(|row| crate::send::flow::HighRiskChainAddress {
                chain_id: row.chain_id,
                address: row.address,
            })
            .collect())
    }
}

#[cfg(test)]
mod paid_address_tests {
    use crate::service::WalletService;
    use crate::store::persistence_models::TransactionRecord;
    use serde_json::json;

    fn row(id: &str, kind: &str, amount: &str, address: &str) -> TransactionRecord {
        asset_row(id, kind, amount, address, "ethereum:native")
    }

    fn asset_row(
        id: &str,
        kind: &str,
        amount: &str,
        address: &str,
        deployment: &str,
    ) -> TransactionRecord {
        serde_json::from_value(json!({
            "id": id, "walletId": "W", "walletName": "W", "kind": kind, "status": "confirmed",
            "deploymentId": deployment,
            "chainId": "ethereum", "transactionHash": format!("hash-{id}"), "amount": amount,
            "symbol": "ETH", "assetDisplayName": "Ether", "address": address,
            "createdAtUnix": 1.0
        }))
        .unwrap()
    }

    /// Only an address the wallet paid counts as one it has sent to. A
    /// payment received from a lookalike address, and a transfer of nothing
    /// a token contract records from the wallet to one, are rows anyone can
    /// put in a wallet's history, and so is a transfer of any amount from
    /// the wallet that a contract of the poisoner's own records. Counted,
    /// they silenced the new-address warning for exactly the address a
    /// poisoner wants paid.
    #[tokio::test]
    async fn only_an_address_the_wallet_paid_is_one_it_has_sent_to() {
        let service = WalletService::new(vec![]).unwrap();
        let database = crate::test_support::temp_path("paid-addresses.sqlite");
        service.opened(database.string()).await.unwrap();
        let usdc = crate::catalog::tokens::deployment_id_for(
            crate::registry::Chain::Ethereum,
            Some("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48"),
        )
        .unwrap();
        assert!(crate::catalog::tokens::deployment(&usdc).is_some());
        service
            .upsert_history_records(vec![
                row("paid", "send", "0.5", "0xpaid"),
                row("dust-in", "receive", "0.000001", "0xlookalike"),
                row("zero-out", "send", "0", "0xspoofed"),
                row("zero-out-decimal", "send", "0.000", "0xspoofed2"),
                row("staked", "stake", "3", "0xvalidator"),
                asset_row("listed", "send", "25", "0xpaidtoken", &usdc),
                asset_row(
                    "unlisted",
                    "send",
                    "25",
                    "0xfaketoken",
                    "ethereum:erc20:0x00000000000000000000000000000000000000aa",
                ),
            ])
            .await
            .unwrap();
        let mut paid: Vec<String> = service
            .paid_addresses()
            .await
            .unwrap()
            .into_iter()
            .map(|entry| entry.address)
            .collect();
        paid.sort();
        assert_eq!(paid, ["0xpaid", "0xpaidtoken"]);
    }
}

#[cfg(test)]
mod self_send_warning_tests {
    use super::without_new_address_for_self_send;
    use crate::send::flow::HighRiskSendWarning;

    #[test]
    fn a_self_send_is_not_a_new_destination() {
        let warnings = vec![
            HighRiskSendWarning::NewAddress,
            HighRiskSendWarning::LargeSend {
                percent: 50,
                symbol: "ETH".into(),
            },
        ];
        assert_eq!(
            without_new_address_for_self_send(warnings.clone(), true),
            vec![HighRiskSendWarning::LargeSend {
                percent: 50,
                symbol: "ETH".into()
            }]
        );
        assert_eq!(
            without_new_address_for_self_send(warnings.clone(), false),
            warnings
        );
    }
}

#[cfg(test)]
mod preflight_tests {
    use super::*;
    use crate::registry::Chain;
    use crate::store::state::WalletState;
    use crate::store::wallet_domain::AssetHolding;
    use crate::store::wallet_domain::TokenPreferenceEntry;

    fn holding(
        chain: crate::registry::Chain,
        symbol: &str,
        standard: Option<crate::registry::TokenStandard>,
        contract: Option<&str>,
    ) -> AssetHolding {
        AssetHolding {
            id: String::new(),
            name: symbol.to_string(),
            symbol: symbol.to_string(),
            coingecko_id: String::new(),
            chain_id: chain,
            token_standard: standard,
            contract_address: contract.map(str::to_string),
            amount: "10".into(),
        }
    }

    fn known(
        chain: Chain,
        standard: crate::registry::TokenStandard,
        contract: &str,
    ) -> TokenPreferenceEntry {
        TokenPreferenceEntry {
            is_built_in: false,
            token: crate::catalog::tokens::TokenDeploymentEntry {
                deployment_id: crate::catalog::tokens::protocol_deployment_id(
                    chain, standard, contract,
                )
                .expect("valid protocol fixture"),
                token_id: "fixture:token".into(),
                chain_id: chain,
                name: "Token".into(),
                symbol: "TOK".into(),
                token_standard: Some(standard),
                contract: contract.to_string(),
                coingecko_id: String::new(),
                coinpaprika_id: String::new(),
                decimals: 6,
                tags: Vec::new(),
                color: None,
                artwork_name: String::new(),
            },
        }
    }

    /// Tracking a mint is what makes a Solana token sendable, from the token
    /// list core holds. The preview and submit paths each asked this on their
    /// own side before, and the send button a third time.
    #[tokio::test]
    async fn sendability_follows_the_token_list_core_holds() {
        let service = WalletService::new(Vec::new()).expect("service");
        // A mint the catalog does not ship.
        let mint = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
        let standard = Chain::Solana.token_standard_for_identifier(mint).unwrap();
        {
            let mut state = service.wallet_state.write().await;
            let mut wallet = WalletState::single_address(
                "w1",
                "W",
                crate::registry::Chain::Solana,
                "SoLaddr",
                None,
                false,
            );
            wallet.holdings = vec![holding(
                crate::registry::Chain::Solana,
                "USDC",
                Some(standard),
                Some(mint),
            )];
            state.wallets.push(wallet);
        }
        let preflight = || {
            service.send_submit_preflight(
                "w1".into(),
                format!("solana:spl:{mint}"),
                "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin".into(),
                "1".into(),
            )
        };

        assert!(
            preflight().await.is_err(),
            "an untracked mint is not sendable"
        );
        service.wallet_state.write().await.token_preferences =
            vec![known(Chain::Solana, standard, mint)];
        let known_now = preflight().await.expect("a tracked mint is sendable");
        assert_eq!(known_now.token_contract_address.as_deref(), Some(mint));
    }

    /// A wallet or holding core cannot find is refused, not guessed at.
    #[tokio::test]
    async fn a_send_for_an_unknown_wallet_is_refused() {
        let service = WalletService::new(Vec::new()).expect("service");
        let err = service
            .send_submit_preflight(
                "nope".into(),
                "bitcoin:native".into(),
                "bc1qexample".into(),
                "1".into(),
            )
            .await;
        assert!(err.is_err(), "no wallet, no send");
    }

    #[tokio::test]
    async fn a_send_resolves_its_holding_by_chain_and_symbol() {
        let service = WalletService::new(Vec::new()).expect("service");
        {
            let mut state = service.wallet_state.write().await;
            let mut wallet = WalletState::single_address(
                "w1",
                "W",
                crate::registry::Chain::Bitcoin,
                "bc1qowner",
                None,
                false,
            );
            wallet.holdings = vec![holding(crate::registry::Chain::Bitcoin, "BTC", None, None)];
            state.wallets.push(wallet);
        }
        let plan = service
            .send_submit_preflight(
                "w1".into(),
                "bitcoin:native".into(),
                "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4".into(),
                "1".into(),
            )
            .await
            .expect("a known wallet and holding");
        assert_eq!(plan.chain, Chain::Bitcoin);
        assert_eq!(plan.symbol, "BTC");
        assert_eq!(plan.amount, "1");
    }
}
