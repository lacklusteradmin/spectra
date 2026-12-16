use super::*;
#[cfg(test)]
mod fee_estimates_are_typed {
    use crate::registry::Chain;
    use crate::service::WalletService;

    /// The static-fee chains quote the catalog's number, scaled by their own
    /// decimals. No network: `static_fee_units` is catalog data, so these arms
    /// never build a client. Sui's is the gas budget its send then carries:
    /// one under 2,000 times the reference gas price (1,000,000 MIST at a
    /// price of 500) is refused by every node, so a quote of 1,000 MIST
    /// built sends that could not be executed.
    #[tokio::test]
    async fn a_static_fee_chain_quotes_the_catalog_scaled_by_its_decimals() {
        let service = WalletService::new(Vec::new()).expect("service");
        for (chain, units) in [
            (Chain::Solana, 5000),
            (Chain::Cardano, 170000),
            (Chain::Sui, 10_000_000),
            (Chain::Icp, 10000),
        ] {
            let fee = service.native_fee_estimate(chain).await.expect("fee");
            assert_eq!(fee.units, units, "{}", chain.str_id());
        }
    }

    /// Both NEAR networks quote their own live protocol, including the
    /// implicit receiver's creation costs and minimum gas purchase price.
    #[tokio::test]
    async fn near_networks_quote_live_protocol_prepayment() {
        use crate::service::{ChainEndpoints, EndpointCapability};
        use serde_json::{Value, json};
        use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
        for (chain, network) in [(Chain::Near, "mainnet"), (Chain::NearTestnet, "testnet")] {
            let server = MockServer::start().await;
            Mock::given(any())
                .respond_with(move |request: &Request| {
                    let request: Value = serde_json::from_slice(&request.body).unwrap();
                    let result = match request["method"].as_str().unwrap() {
                        "status" => json!({"chain_id":network}),
                        "gas_price" => json!({"gas_price":"100000000"}),
                        "EXPERIMENTAL_protocol_config" => {
                            serde_json::from_str::<Value>(include_str!(
                                "../../../tests/fixtures/near-staking-fee-protocol86.json"
                            ))
                            .unwrap()
                        }
                        other => panic!("Unexpected method {other}"),
                    };
                    ResponseTemplate::new(200)
                        .set_body_json(json!({"jsonrpc":"2.0","id":request["id"],"result":result}))
                })
                .mount(&server)
                .await;
            let service = WalletService::serving(vec![ChainEndpoints {
                chain_id: chain,
                capabilities: vec![EndpointCapability::Fee, EndpointCapability::Verification],
                endpoints: vec![server.uri()],
            }])
            .unwrap();
            let fee = service.native_fee_estimate(chain).await.unwrap();
            assert_eq!(fee.units, 7607442456250000000000);
        }
    }

    /// Protocol dispatch must keep the testnet's configured endpoint.
    #[tokio::test]
    async fn live_fee_testnets_use_their_own_protocol_endpoints() {
        use crate::service::{ChainEndpoints, EndpointCapability};
        use serde_json::json;
        use wiremock::{
            Mock, MockServer, ResponseTemplate,
            matchers::{method, path},
        };

        for (chain, verb, route, response, units) in [
            (
                Chain::XrpTestnet,
                "POST",
                "/",
                json!({"result":{"drops":{"open_ledger_fee":"13"}}}),
                13,
            ),
            (
                Chain::StellarTestnet,
                "GET",
                "/fee_stats",
                json!({"fee_charged":{"mode":"137"}}),
                137,
            ),
            (
                Chain::AptosTestnet,
                "GET",
                "/estimate_gas_price",
                json!({"gas_estimate":173}),
                1730000,
            ),
        ] {
            let server = MockServer::start().await;
            Mock::given(method(verb))
                .and(path(route))
                .respond_with(ResponseTemplate::new(200).set_body_json(response))
                .expect(1)
                .mount(&server)
                .await;
            let service = WalletService::serving(vec![ChainEndpoints {
                chain_id: chain,
                capabilities: vec![EndpointCapability::Fee],
                endpoints: vec![server.uri()],
            }])
            .expect("service");
            let fee = service
                .native_fee_estimate(chain)
                .await
                .expect("live testnet fee");
            assert_eq!(fee.units, units);
        }
    }

    #[tokio::test]
    async fn aptos_preview_reserves_the_entire_signed_gas_budget() {
        use crate::service::{ChainEndpoints, EndpointCapability};
        use serde_json::json;
        use wiremock::{
            Mock, MockServer, ResponseTemplate,
            matchers::{body_json, method, path},
        };

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/estimate_gas_price"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"gas_estimate":100})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/view"))
            .and(body_json(json!({
                "function":"0x1::coin::balance",
                "type_arguments":["0x1::aptos_coin::AptosCoin"],
                "arguments":["0x1"]
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!(["200000000"])))
            .expect(1)
            .mount(&server)
            .await;
        let service = WalletService::serving(vec![ChainEndpoints {
            chain_id: Chain::AptosTestnet,
            capabilities: vec![EndpointCapability::Fee, EndpointCapability::Balance],
            endpoints: vec![server.uri()],
        }])
        .expect("service");
        let preview = service
            .fetch_shared_send_preview(Chain::AptosTestnet, "0x1".into())
            .await
            .expect("preview");
        // 100 octas for each of the 10,000 gas units the transaction reserves.
        assert_eq!(
            preview.fee_basis.map(|note| note.to_string()).as_deref(),
            Some("100 octas/unit")
        );
        assert_eq!(preview.estimated_network_fee, "0.01");
        assert_eq!(preview.spendable_balance, "2");
        assert_eq!(preview.max_sendable, "1.99");
    }

    #[tokio::test]
    async fn aptos_refuses_zero_or_unrepresentable_gas_budgets() {
        use crate::service::{ChainEndpoints, EndpointCapability};
        use serde_json::json;
        use wiremock::{
            Mock, MockServer, ResponseTemplate,
            matchers::{method, path},
        };

        for price in [0, u64::MAX] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/estimate_gas_price"))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({"gas_estimate":price})),
                )
                .expect(1)
                .mount(&server)
                .await;
            let service = WalletService::serving(vec![ChainEndpoints {
                chain_id: Chain::Aptos,
                capabilities: vec![EndpointCapability::Fee],
                endpoints: vec![server.uri()],
            }])
            .expect("service");
            assert!(service.native_fee_estimate(Chain::Aptos).await.is_err());
        }
    }

    /// A chain with no fee to quote is an error naming it, where the JSON
    /// version returned `{"note": "fee estimation not supported…"}` that the
    /// caller then read zeros out of. Nothing routes such a chain here —
    /// `has_shared_send_preview` covers twelve, all of which answer — so this is
    /// the guard, not a live path.
    #[tokio::test]
    async fn a_chain_with_no_fee_is_a_named_error() {
        let service = WalletService::new(Vec::new()).expect("service");
        let err = service
            .native_fee_estimate(Chain::Ethereum)
            .await
            .expect_err("EVM has its own preview path, not this one");
        assert!(format!("{err:?}").contains("Ethereum"));
    }
}

/// A wallet holding one asset, so a probe named by wallet and holding has
/// something to look up. `token` is `None` for the chain's own asset, and
/// otherwise the contract and precision of the row that vouches for it —
/// which goes into the token preferences beside the holding, because an
/// unvouched token is a refusal rather than a probe.
#[cfg(test)]
async fn seed_probe_holding(
    service: &WalletService,
    chain: Chain,
    symbol: &str,
    token: Option<(&str, u32)>,
) -> String {
    use crate::store::state::WalletState;
    use crate::store::wallet_domain::{AssetHolding, TokenPreferenceEntry};
    let mut state = service.wallet_state.write().await;
    let mut wallet =
        WalletState::single_address("probe-wallet", "Probe", chain, "sender", None, false);
    wallet.holdings = vec![AssetHolding {
        id: String::new(),
        name: symbol.to_string(),
        symbol: symbol.to_string(),
        coingecko_id: String::new(),
        chain_id: chain,
        token_standard: if let Some((contract, _)) = token {
            chain.token_standard_for_identifier(contract)
        } else {
            None
        },
        contract_address: token.map(|(contract, _)| contract.to_string()),
        amount: "1".into(),
    }];
    state.wallets.push(wallet);
    if let Some((contract, decimals)) = token {
        state.token_preferences.push(TokenPreferenceEntry {
            is_built_in: false,
            token: crate::catalog::tokens::TokenDeploymentEntry {
                deployment_id: "fixture:token".into(),
                token_id: "fixture:token".into(),
                chain_id: chain,
                name: symbol.to_string(),
                symbol: symbol.to_string(),
                token_standard: chain.token_standard_for_identifier(contract),
                contract: contract.to_string(),
                coingecko_id: String::new(),
                coinpaprika_id: String::new(),
                decimals,
                tags: Vec::new(),
                color: None,
                artwork_name: String::new(),
            },
        });
    }
    state.wallets.last().unwrap().holdings[0].deployment_id()
}

#[cfg(test)]
fn trc20_contract_fixture() -> String {
    // A synthetic address with a real TRON prefix and checksum. Its metadata
    // belongs to the mock responses, independently of any deployed token.
    bs58::encode([0x41; 21]).with_check().into_string()
}

#[cfg(test)]
mod a_destination_probe_refuses_before_it_guesses {
    use crate::service::WalletService;

    /// An asset core cannot identify is an error, not a verdict.
    ///
    /// The shape this replaces had a `default` arm that answered
    /// `(nil, nil)` — no warning — for anything it did not recognise, so a
    /// chain the front end could not resolve looked exactly like a
    /// destination that had passed the check. Silence is the wrong answer to
    /// "is this address safe to send to"; the caller has to know the question
    /// was not asked. The composer that named the token itself had the same
    /// hole from the other side: it cleared the probe and showed nothing when
    /// it could not identify one. No network: both refusals precede the reads.
    #[tokio::test]
    async fn an_unfindable_holding_is_an_error_and_not_a_clean_verdict() {
        let service = WalletService::new(Vec::new()).expect("service");
        let missing = service
            .send_destination_risk(
                "no-such-wallet".into(),
                "bitcoin:native".into(),
                "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq".into(),
            )
            .await;
        assert!(
            missing.is_err(),
            "a holding core does not have must not answer with a verdict"
        );

        // The wallet is there and holds the asset, but nothing vouches for the
        // contract — so there is no balance to ask about, and saying so is the
        // answer.
        let service = WalletService::new(Vec::new()).expect("service");
        let key = super::seed_probe_holding(
            &service,
            crate::registry::Chain::Ethereum,
            "TOK",
            Some((&format!("0x{}", "22".repeat(20)), 6)),
        )
        .await;
        service.wallet_state.write().await.token_preferences.clear();
        let untracked = service
            .send_destination_risk("probe-wallet".into(), key, format!("0x{}", "33".repeat(20)))
            .await;
        let refusal = untracked
            .expect_err("an unvouched token has no balance to report")
            .to_string();
        assert!(
            refusal.contains("TOK") && refusal.contains("tracks"),
            "the refusal names the asset and why: {refusal}"
        );
    }
}

#[cfg(test)]
mod destination_resolution_tests {
    use crate::service::WalletService;

    /// A reviewed destination binds the send: the same address verifies, a
    /// different one requires a new review.
    #[tokio::test]
    async fn a_changed_destination_requires_a_new_review() {
        let service = WalletService::new(Vec::new()).expect("service");
        let reviewed = "0x1111111111111111111111111111111111111111";
        let changed = "0x2222222222222222222222222222222222222222";
        let same = service
            .verify_send_destination(
                crate::registry::Chain::Ethereum,
                reviewed.into(),
                reviewed.into(),
            )
            .await
            .expect("the reviewed address verifies");
        assert_eq!(same.address, reviewed);
        assert!(
            service
                .verify_send_destination(
                    crate::registry::Chain::Ethereum,
                    changed.into(),
                    reviewed.into()
                )
                .await
                .is_err()
        );
    }

    /// A valid address comes back in the chain's own form, and says no name
    /// was involved. Offline: no branch that touches the network is reached.
    #[tokio::test]
    async fn a_valid_address_is_normalized_and_not_a_name() {
        let service = WalletService::new(Vec::new()).expect("service");
        let resolved = service
            .resolve_send_destination(
                crate::registry::Chain::Ethereum,
                "  0xAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA  ".into(),
            )
            .await
            .expect("a valid EVM address resolves to itself");
        assert_eq!(
            resolved.address,
            "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
        assert!(!resolved.used_ens);
    }

    /// Nothing typed is refused rather than resolved to the empty string.
    #[tokio::test]
    async fn an_empty_destination_is_refused() {
        let service = WalletService::new(Vec::new()).expect("service");
        let err = service
            .resolve_send_destination(crate::registry::Chain::Bitcoin, "   ".into())
            .await
            .expect_err("an empty destination is not an address");
        assert!(format!("{err:?}").contains("Bitcoin"));
    }

    /// A `.eth` name on a chain that does not run the registry is refused
    /// before any lookup, which is the stricter of the two readings and what
    /// `Chain::resolves_ens_names` states.
    ///
    /// Offline by construction: the refusal happens before the resolver is
    /// called, so a network-less test proves the branch and not the timeout.
    #[tokio::test]
    async fn a_name_is_not_looked_up_off_the_chain_that_registers_it() {
        let service = WalletService::new(Vec::new()).expect("service");
        for chain_id in [
            crate::registry::Chain::Arbitrum,
            crate::registry::Chain::Base,
            crate::registry::Chain::Polygon,
            crate::registry::Chain::Bitcoin,
        ] {
            let err = service
                .resolve_send_destination(chain_id, "vitalik.eth".into())
                .await
                .expect_err("a name off Ethereum is not a destination");
            assert!(
                format!("{err:?}").contains("valid"),
                "{chain_id} should refuse the name, got {err:?}"
            );
        }
    }
}

#[cfg(test)]
mod failed_reads {
    use super::*;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

    /// The send path is the caller that must not read an absent balance as a
    /// zero. `fetch_token_balances` leaves out a token it could not read so a
    /// refresh keeps the last known amount on screen; here that same absence
    /// has to be a refusal, because everything a send decides — whether this
    /// is the whole balance, whether the amount fits — is computed from it.
    #[tokio::test]
    async fn an_unreadable_token_balance_is_not_an_empty_wallet() {
        let server = MockServer::start().await;
        // Only the token read fails. The balance and the history run
        // concurrently and `try_join!` reports whichever errors first, so a
        // mock that failed both would be asserting on which future lost a
        // race — and did, intermittently, under a loaded test run.
        Mock::given(any())
            .respond_with(|req: &Request| {
                let body: serde_json::Value = req.body_json().unwrap();
                // Token reads arrive batched; each call answers on its own.
                let answer = |call: &serde_json::Value| {
                    if call["method"] == "eth_call" {
                        json!({
                            "jsonrpc": "2.0", "id": call["id"],
                            "error": {"code": -32000, "message": "no code at address"},
                        })
                    } else {
                        json!({"jsonrpc": "2.0", "id": call["id"], "result": "0x1"})
                    }
                };
                ResponseTemplate::new(200).set_body_json(match body.as_array() {
                    Some(batch) => json!(batch.iter().map(answer).collect::<Vec<_>>()),
                    None => answer(&body),
                })
            })
            .mount(&server)
            .await;
        let service = WalletService::serving(vec![ChainEndpoints {
            capabilities: EndpointCapability::ALL.to_vec(),
            chain_id: crate::registry::Chain::Ethereum,
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        let contract = format!("0x{}", "22".repeat(20));
        let key =
            seed_probe_holding(&service, Chain::Ethereum, "TEST", Some((&contract, 18))).await;
        let risk = service
            .send_destination_risk("probe-wallet".into(), key, format!("0x{}", "33".repeat(20)))
            .await;
        assert!(
            risk.unwrap_err().to_string().contains("unavailable"),
            "an unread balance must not reach a send as zero"
        );
    }

    #[tokio::test]
    async fn evm_preview_requires_every_rpc_and_valid_amount() {
        for failed in [
            "",
            "eth_getTransactionCount",
            "eth_getBalance",
            "eth_estimateGas",
            "eth_feeHistory",
            "reward",
        ] {
            let server = MockServer::start().await;
            Mock::given(any()).respond_with(move |req: &Request| {
                let body: serde_json::Value = req.body_json().unwrap();
                let method = body["method"].as_str().unwrap();
                let result = match method {
                    "eth_getTransactionCount" => json!("0x7"),
                    "eth_getBalance" => json!("0xde0b6b3a7640000"),
                    "eth_estimateGas" => json!("0x7530"),
                    "eth_feeHistory" if failed == "reward" => json!({"baseFeePerGas":["0x1"]}),
                    "eth_feeHistory" => json!({"baseFeePerGas":["0x1"],"reward":[["0x2"]]}),
                    _ => panic!("unexpected method {method}"),
                };
                let response = if failed == method {
                    json!({"jsonrpc":"2.0","id":body["id"],"error":{"code":-32000,"message":"unavailable"}})
                } else { json!({"jsonrpc":"2.0","id":body["id"],"result":result}) };
                ResponseTemplate::new(200).set_body_json(response)
            }).mount(&server).await;
            let service = WalletService::serving(vec![ChainEndpoints {
                capabilities: EndpointCapability::ALL.to_vec(),
                chain_id: crate::registry::Chain::Ethereum,
                endpoints: vec![server.uri()],
            }])
            .unwrap();
            let preview = service
                .fetch_evm_send_preview(
                    crate::registry::Chain::Ethereum,
                    format!("0x{}", "11".repeat(20)),
                    crate::send::evm::TransferCall {
                        to: format!("0x{}", "22".repeat(20)),
                        value: 1,
                        data: Vec::new(),
                    },
                    None,
                    None,
                )
                .await;
            if failed.is_empty() {
                let crate::send::preview_types::SendFeeTerms::Evm { terms } =
                    preview.unwrap().terms
                else {
                    panic!("EVM terms");
                };
                assert_eq!(terms.nonce, 7);
                assert_eq!(terms.gas_limit, 36000);
            } else {
                assert!(preview.is_err(), "{failed}");
            }
        }
    }

    #[tokio::test]
    async fn trc20_zero_is_valid_but_failed_metadata_is_not_a_zero_balance() {
        use wiremock::matchers::body_partial_json;
        for valid in [true, false] {
            let server = MockServer::start().await;
            for (selector, result) in [
                ("balanceOf(address)", "0".repeat(64)),
                ("decimals()", format!("{:064x}", 6)),
                ("symbol()", format!("{:0<64}", hex::encode("TEST"))),
            ] {
                let response = if !valid && selector == "symbol()" {
                    json!({})
                } else {
                    json!({"constant_result":[result]})
                };
                Mock::given(body_partial_json(json!({"function_selector":selector})))
                    .respond_with(ResponseTemplate::new(200).set_body_json(response))
                    .mount(&server)
                    .await;
            }
            let service = WalletService::serving(vec![ChainEndpoints {
                capabilities: EndpointCapability::ALL.to_vec(),
                chain_id: crate::registry::Chain::Tron,
                endpoints: vec![server.uri()],
            }])
            .unwrap();
            let result = service
                .fetch_token_balances(
                    crate::registry::Chain::Tron,
                    "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7".into(),
                    vec![TokenDescriptor {
                        standard: None,
                        contract: trc20_contract_fixture(),
                        symbol: "TEST".into(),
                        decimals: 18,
                        name: None,
                    }],
                )
                .await;
            let rows = result.expect("one token's failure is not the request's");
            if valid {
                // A contract that answers zero holds zero.
                assert_eq!(rows[0].balance_raw, "0");
                assert_eq!(rows[0].decimals, 6);
            } else {
                // A contract that does not answer is left out. It must never
                // arrive as a zero: `send_destination_risk` reads this row and
                // would take the absence for an empty wallet.
                assert!(rows.is_empty(), "{rows:?}");
            }
        }
    }
}

/// A send preview's "spendable" is a fact about the asset the amount field
/// moves, not about whatever the chain pays gas in.
#[cfg(test)]
mod a_preview_quotes_the_asset_it_moves {
    use super::*;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

    /// One ETH held, and 250 of an 8-decimal token.
    const ETH_BALANCE_WEI: &str = "0xde0b6b3a7640000";
    const TOKEN_DECIMALS: u128 = 8;
    const TOKEN_RAW: u128 = 25_000_000_000; // 250.0 at 8 decimals
    const TOKEN_DISPLAY: &str = "250";

    /// Answer one JSON-RPC call. `eth_call` dispatches on the ABI selector so
    /// the token contract can hold a balance the account does not.
    fn rpc_result(method: &str, params: &serde_json::Value) -> serde_json::Value {
        match method {
            "eth_getTransactionCount" => json!("0x7"),
            "eth_getBalance" => json!(ETH_BALANCE_WEI),
            "eth_estimateGas" => json!("0x7530"),
            "eth_feeHistory" => json!({"baseFeePerGas": ["0x1"], "reward": [["0x2"]]}),
            "eth_call" => {
                let data = params[0]["data"].as_str().unwrap_or_default();
                let selector = data.trim_start_matches("0x").get(..8).unwrap_or_default();
                match selector {
                    "70a08231" => json!(format!("0x{TOKEN_RAW:064x}")),
                    "313ce567" => json!(format!("0x{TOKEN_DECIMALS:064x}")),
                    "95d89b41" => json!(format!("0x{:0<64}", hex::encode("TEST"))),
                    // ERC-165: a fungible token claims no NFT interface.
                    "01ffc9a7" => json!(format!("0x{:064x}", 0)),
                    other => panic!("unexpected eth_call selector {other}"),
                }
            }
            other => panic!("unexpected method {other}"),
        }
    }

    /// A node that answers single calls and JSON-RPC batches alike — token
    /// reads are batched and the account's own reads are not.
    async fn evm_node() -> MockServer {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(|req: &Request| {
                let body: serde_json::Value = req.body_json().unwrap();
                let answer = |call: &serde_json::Value| {
                    json!({
                        "jsonrpc": "2.0",
                        "id": call["id"],
                        "result": rpc_result(call["method"].as_str().unwrap(), &call["params"]),
                    })
                };
                ResponseTemplate::new(200).set_body_json(match body.as_array() {
                    Some(batch) => json!(batch.iter().map(answer).collect::<Vec<_>>()),
                    None => answer(&body),
                })
            })
            .mount(&server)
            .await;
        server
    }

    #[tokio::test]
    async fn owned_preview_uses_wallet_network_and_exact_amount_without_secrets() {
        let server = evm_node().await;
        let service = WalletService::serving(vec![ChainEndpoints {
            capabilities: EndpointCapability::ALL.to_vec(),
            chain_id: crate::registry::Chain::EthereumSepolia,
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        let db = crate::test_support::temp_path("evm-owned-preview.sqlite");
        service.opened(db.to_string_lossy().into()).await.unwrap();
        let key = super::seed_probe_holding(&service, Chain::EthereumSepolia, "tETH", None).await;
        {
            let mut state = service.wallet_state.write().await;
            state.wallets[0].chain_id = crate::registry::Chain::EthereumSepolia;
            state.wallets[0].address = Some(format!("0x{}", "11".repeat(20)));
        }
        for amount in ["NaN", "-1", "0.0000000000000000001"] {
            assert!(matches!(
                service
                    .preview_owned_evm_send(
                        "probe-wallet".into(),
                        key.clone(),
                        amount.into(),
                        "".into(),
                        None,
                        None
                    )
                    .await,
                Err(crate::error::SpectraBridgeError::InvalidInput { .. })
            ));
        }
        assert!(server.received_requests().await.unwrap().is_empty());
        let preview = service
            .preview_owned_evm_send(
                "probe-wallet".into(),
                key,
                "1.1".into(),
                "".into(),
                None,
                None,
            )
            .await
            .unwrap();
        assert!(matches!(
            preview.terms,
            crate::send::preview_types::SendFeeTerms::Evm { .. }
        ));
        let requests = server.received_requests().await.unwrap();
        let estimate = requests
            .iter()
            .map(|r| r.body_json::<serde_json::Value>().unwrap())
            .find(|r| r["method"] == "eth_estimateGas")
            .unwrap();
        assert_eq!(estimate["params"][0]["value"], "0xf43fc2c04ee0000");
    }

    /// A token transfer carries its amount in the calldata and moves no
    /// ether, so its value is zero.
    async fn preview(
        server: &MockServer,
        call: crate::send::evm::TransferCall,
    ) -> crate::send::preview_types::SendPreview {
        let service = WalletService::serving(vec![ChainEndpoints {
            capabilities: EndpointCapability::ALL.to_vec(),
            chain_id: crate::registry::Chain::Ethereum,
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        service
            .fetch_evm_send_preview(
                crate::registry::Chain::Ethereum,
                format!("0x{}", "11".repeat(20)),
                call,
                None,
                None,
            )
            .await
            .expect("preview")
    }

    /// An ERC-20 send moves the token, so the token's balance — scaled by the
    /// contract's own decimals — is what is spendable. This answered with the
    /// sender's ETH balance, which the send sheet then rendered through the
    /// token's formatter: 1 ETH shown as "1 USDC", and "Max" filling in a
    /// number the token transfer could not move.
    #[tokio::test]
    async fn an_erc20_send_is_limited_by_the_token_and_not_by_the_ether() {
        let server = evm_node().await;
        let call = crate::send::evm::transfer_call(
            crate::registry::Chain::Ethereum,
            &format!("0x{}", "33".repeat(20)),
            "0.000001",
            Some((&format!("0x{}", "22".repeat(20)), 6)),
        )
        .unwrap();
        let value = preview(&server, call).await;

        assert_eq!(value.spendable_balance, TOKEN_DISPLAY);
        assert_ne!(
            value.spendable_balance, "1",
            "the gas coin's balance is not the token's"
        );
        // The fee is still quoted in the gas coin: it is a separate claim.
        let fee_wei = crate::amount::decimal::to_units(&value.estimated_network_fee, 18).unwrap();
        assert!(fee_wei > 0);
    }

    /// A native send pays its fee out of the balance it is moving, so the fee
    /// still comes off the top. Unchanged — asserted here so the token arm
    /// cannot be made to swallow this one.
    #[tokio::test]
    async fn a_native_send_still_nets_the_fee_off_its_own_balance() {
        let server = evm_node().await;
        let value = preview(
            &server,
            crate::send::evm::TransferCall {
                to: format!("0x{}", "33".repeat(20)),
                value: 1_000_000_000_000_000,
                data: Vec::new(),
            },
        )
        .await;

        let fee_wei = crate::amount::decimal::to_units(&value.estimated_network_fee, 18).unwrap();
        assert!(fee_wei > 0);
        // One ether less the fee, to the wei.
        assert_eq!(
            value.spendable_balance,
            crate::amount::decimal::from_units(1_000_000_000_000_000_000 - fee_wei, 18)
        );
    }

    /// TRC-20 decimals are the contract's. The fixed `1e6` that stood here is
    /// TRX's own scale, so an 18-decimal token was quoted at 10^12 times the
    /// holding it is — and "Max" offered it. Its fee is the energy and
    /// bandwidth a transfer burns, in TRX.
    #[tokio::test]
    async fn a_trc20_preview_scales_by_the_contract_and_not_by_trx() {
        use wiremock::matchers::{body_partial_json, path};

        let server = MockServer::start().await;
        // 4.2 of an 18-decimal token.
        let raw: u128 = 4_200_000_000_000_000_000;
        for (selector, result) in [
            ("balanceOf(address)", format!("{raw:064x}")),
            ("decimals()", format!("{:064x}", 18)),
            ("symbol()", format!("{:0<64}", hex::encode("TEST"))),
        ] {
            Mock::given(body_partial_json(json!({"function_selector": selector})))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({"constant_result": [result]})),
                )
                .mount(&server)
                .await;
        }
        // An account with its free bandwidth and no energy, at mainnet's
        // prices, whose transfer uses 130,285 energy: 13.0285 TRX burned.
        for (at, answer) in [
            (
                "/wallet/triggerconstantcontract",
                json!({"result": {"result": true}, "energy_used": 130_285}),
            ),
            (
                "/wallet/getaccount",
                json!({"address": "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7", "balance": 20_000_000}),
            ),
            ("/wallet/getaccountresource", json!({"freeNetLimit": 600})),
            (
                "/wallet/getchainparameters",
                json!({"chainParameter": [
                    {"key": "getTransactionFee", "value": 1_000},
                    {"key": "getEnergyFee", "value": 100},
                    {"key": "getCreateAccountFee", "value": 100_000},
                    {"key": "getCreateNewAccountBandwidthRate", "value": 1},
                    {"key": "getCreateNewAccountFeeInSystemContract", "value": 1_000_000}]}),
            ),
        ] {
            Mock::given(path(at))
                .respond_with(ResponseTemplate::new(200).set_body_json(answer))
                .mount(&server)
                .await;
        }
        let service = WalletService::serving(vec![ChainEndpoints {
            capabilities: EndpointCapability::ALL.to_vec(),
            chain_id: crate::registry::Chain::Tron,
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        let value = service
            .fetch_tron_send_preview(
                Chain::Tron,
                "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7".into(),
                "TEST".into(),
                trc20_contract_fixture(),
                None,
            )
            .await
            .expect("preview");

        assert_eq!(value.spendable_balance, "4.2");
        assert_eq!(value.max_sendable, "4.2");
        assert_eq!(value.estimated_network_fee, "13.0285");
    }

    /// A token balance nobody could read is not a zero holding — the send
    /// sheet decides whether the amount fits from this number.
    #[tokio::test]
    async fn an_unreadable_trc20_balance_refuses_rather_than_quoting_zero() {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let service = WalletService::serving(vec![ChainEndpoints {
            capabilities: EndpointCapability::ALL.to_vec(),
            chain_id: crate::registry::Chain::Tron,
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        let result = service
            .fetch_tron_send_preview(
                Chain::Tron,
                "TLa2f6VPqDgRE67v1736s7bJ8Ray5wYjU7".into(),
                "TEST".into(),
                trc20_contract_fixture(),
                None,
            )
            .await;
        assert!(
            result.is_err(),
            "an unread balance must not quote a maximum"
        );
        assert!(
            !server.received_requests().await.unwrap().is_empty(),
            "a valid protocol identifier must reach the failing provider"
        );
    }
}

#[cfg(test)]
mod destination_probe_tests {
    use super::*;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
    #[tokio::test]
    async fn evm_activity_uses_one_balance_read_and_never_guesses_after_failure() {
        for nonce in [Some("0x1"), Some("0x0"), None] {
            let server = MockServer::start().await;
            Mock::given(any()).respond_with(move |request: &Request| {
                let body: serde_json::Value = request.body_json().unwrap();
                let method = body["method"].as_str().unwrap();
                let value = match method {
                    "eth_getBalance" => Some("0x0"),
                    "eth_getTransactionCount" => nonce,
                    _ => panic!("unexpected RPC {method}")
                };
                ResponseTemplate::new(200).set_body_json(match value {
                    Some(value) => json!({"jsonrpc":"2.0","id":body["id"],"result":value}),
                    None => json!({"jsonrpc":"2.0","id":body["id"],"error":{"code":-32000,"message":"offline"}})
                })
            }).mount(&server).await;
            // Zero nonce on BNB needs its keyed explorer: without a key the
            // result is unknown/error, rather than an invented empty history.
            let service = WalletService::serving(vec![ChainEndpoints {
                capabilities: EndpointCapability::ALL.to_vec(),
                chain_id: Chain::BnbChain,
                endpoints: vec![server.uri()],
            }])
            .unwrap();
            let key = seed_probe_holding(&service, Chain::BnbChain, "BNB", None).await;
            let result = service
                .send_destination_risk("probe-wallet".into(), key, format!("0x{}", "44".repeat(20)))
                .await;
            if nonce == Some("0x1") {
                let risk = result.unwrap();
                assert!(risk.has_history);
                assert!(risk.balance_is_zero);
            } else {
                assert!(result.is_err());
            }
            let requests = server.received_requests().await.unwrap();
            let balances = requests
                .iter()
                .filter(|r| {
                    r.body_json::<serde_json::Value>().unwrap()["method"] == "eth_getBalance"
                })
                .count();
            assert!(balances <= 1, "duplicate balance request");
            if nonce == Some("0x1") {
                assert_eq!(balances, 1);
                assert_eq!(requests.len(), 2);
            }
        }
    }
    #[tokio::test]
    async fn a_funded_destination_needs_no_history_read() {
        // Every read but the balance fails, and BNB has no keyed explorer here:
        // a funded address is still known to be in use.
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(|request: &Request| {
                let body: serde_json::Value = request.body_json().unwrap();
                ResponseTemplate::new(200).set_body_json(if body["method"] == "eth_getBalance" {
                    json!({"jsonrpc":"2.0","id":body["id"],"result":"0x1"})
                } else {
                    json!({"jsonrpc":"2.0","id":body["id"],"error":{"code":-32000,"message":"offline"}})
                })
            })
            .mount(&server)
            .await;
        let service = WalletService::serving(vec![ChainEndpoints {
            capabilities: EndpointCapability::ALL.to_vec(),
            chain_id: Chain::BnbChain,
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        let key = seed_probe_holding(&service, Chain::BnbChain, "BNB", None).await;
        let risk = service
            .send_destination_risk("probe-wallet".into(), key, format!("0x{}", "44".repeat(20)))
            .await
            .unwrap();
        assert!(!risk.balance_is_zero);
        assert_eq!(risk.activity, SendDestinationActivity::Funded);
    }
    #[tokio::test]
    async fn successful_empty_history_is_distinct_from_unknown() {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(|request: &Request| {
                let is_history = request.url.query().unwrap_or("").contains("details=txs");
                ResponseTemplate::new(200).set_body_json(if is_history {
                    json!({"transactions":[]})
                } else {
                    json!({"balance":"0"})
                })
            })
            .mount(&server)
            .await;
        let service = WalletService::serving(vec![ChainEndpoints {
            capabilities: EndpointCapability::ALL.to_vec(),
            chain_id: crate::registry::Chain::Litecoin,
            endpoints: vec![server.uri()],
        }])
        .unwrap();
        let key = seed_probe_holding(&service, Chain::Litecoin, "LTC", None).await;
        let risk = service
            .send_destination_risk(
                "probe-wallet".into(),
                key,
                "ltc1qw508d6qejxtdg4y5r3zarvary0c5xw7kgmn4n9".into(),
            )
            .await
            .unwrap();
        assert!(!risk.has_history);
        assert!(risk.balance_is_zero);
    }
}

#[cfg(test)]
mod fresh_destination_tests {
    use super::*;
    #[tokio::test]
    async fn changed_and_failed_ens_reads_cannot_reuse_a_reviewed_address() {
        let old = format!("0x{}", "11".repeat(20));
        let new = format!("0x{}", "22".repeat(20));
        let first = resolve_destination(Chain::Ethereum, "alice.eth".into(), |_| async {
            Ok(Some(old.clone()))
        })
        .await
        .unwrap();
        assert_eq!(first.address, old);
        let second = resolve_destination(Chain::Ethereum, "alice.eth".into(), |_| async {
            Ok(Some(new.clone()))
        })
        .await
        .unwrap();
        assert_eq!(second.address, new);
        assert!(verify_reviewed_destination(Chain::Ethereum, second, &old).is_err());
        assert!(
            resolve_destination(Chain::Ethereum, "alice.eth".into(), |_| async {
                Err(SpectraBridgeError::failure("offline"))
            })
            .await
            .is_err()
        );
        assert!(
            resolve_destination(Chain::Ethereum, "alice.eth".into(), |_| async { Ok(None) })
                .await
                .is_err()
        );
        let third = resolve_destination(Chain::Ethereum, "alice.eth".into(), |_| async {
            Ok(Some(new.clone()))
        })
        .await
        .unwrap();
        assert!(verify_reviewed_destination(Chain::Ethereum, third, &new).is_ok());
    }
}

#[cfg(test)]
mod evm_network_fee_budgets {
    use super::*;
    use crate::send::ethereum::EvmCustomFeeConfiguration;
    use serde_json::Value;
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

    const BALANCE: u128 = 1_000_000_000_000_000_000;
    const L1_FEE: u128 = 100_000;
    const OPERATOR_FEE: u128 = 200_000;

    async fn node(gas: u64, failed_oracle: Option<&'static str>) -> MockServer {
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(move |request: &Request| {
                let body: Value = request.body_json().unwrap();
                let answer = |call: &Value| {
                    let result = match call["method"].as_str().unwrap() {
                        "eth_getTransactionCount" => json!("0x7"),
                        "eth_getBalance" => json!(format!("0x{BALANCE:x}")),
                        "eth_estimateGas" => json!(format!("0x{gas:x}")),
                        "eth_feeHistory" => json!({
                            "baseFeePerGas": ["0x3b9aca00"], "reward": [["0x77359400"]]
                        }),
                        "eth_call" => {
                            let data = call["params"][0]["data"].as_str().unwrap();
                            let selector = &data[2..10];
                            if failed_oracle == Some(selector) {
                                return json!({"jsonrpc":"2.0", "id":call["id"],
                                    "error":{"code":-32000, "message":"oracle unavailable"}});
                            }
                            if failed_oracle == Some("short-word") {
                                json!("0x3e8")
                            } else {
                                let amount = match selector {
                                    "f1c7a58b" => L1_FEE,
                                    "275aedd2" => OPERATOR_FEE,
                                    other => panic!("unexpected oracle selector {other}"),
                                };
                                json!(format!("0x{amount:064x}"))
                            }
                        }
                        other => panic!("unexpected RPC {other}"),
                    };
                    json!({"jsonrpc":"2.0", "id":call["id"], "result":result})
                };
                ResponseTemplate::new(200).set_body_json(match body.as_array() {
                    Some(batch) => json!(batch.iter().map(answer).collect::<Vec<_>>()),
                    None => answer(&body),
                })
            })
            .mount(&server)
            .await;
        server
    }

    fn service(server: &MockServer, chain: Chain) -> std::sync::Arc<WalletService> {
        WalletService::serving(vec![ChainEndpoints {
            chain_id: chain,
            capabilities: EndpointCapability::ALL.to_vec(),
            endpoints: vec![server.uri()],
        }])
        .unwrap()
    }

    async fn calls(server: &MockServer) -> Vec<Value> {
        server
            .received_requests()
            .await
            .unwrap()
            .into_iter()
            .flat_map(|request| {
                let body: Value = request.body_json().unwrap();
                match body {
                    Value::Array(batch) => batch,
                    call => vec![call],
                }
            })
            .collect()
    }

    #[tokio::test]
    async fn monad_plain_transfers_and_contract_calls_reserve_their_actual_gas_policy() {
        for (estimated_gas, expected_limit) in [(21_000, 21_000), (30_000, 32_250)] {
            let server = node(estimated_gas, None).await;
            let preview = service(&server, Chain::Monad)
                .fetch_evm_send_preview(
                    Chain::Monad,
                    format!("0x{}", "11".repeat(20)),
                    crate::send::evm::TransferCall {
                        to: format!("0x{}", "22".repeat(20)),
                        value: 1000000000000000,
                        data: Vec::new(),
                    },
                    None,
                    None,
                )
                .await
                .unwrap();
            let crate::send::preview_types::SendFeeTerms::Evm { terms } = &preview.terms else {
                panic!("EVM terms");
            };
            assert_eq!(terms.gas_limit, expected_limit);
            // The gas budget alone: no operator fee on Monad.
            assert_eq!(
                preview.estimated_network_fee,
                crate::amount::decimal::from_units(
                    u128::from(expected_limit as u64 * 4_000_000_000),
                    18
                )
            );
            assert!(
                calls(&server)
                    .await
                    .iter()
                    .all(|call| call["method"] != "eth_call")
            );
        }
    }

    #[tokio::test]
    async fn world_chain_custom_fee_preview_reserves_execution_l1_and_operator_fees() {
        let server = node(30_000, None).await;
        let preview = service(&server, Chain::WorldChain)
            .fetch_evm_send_preview(
                Chain::WorldChain,
                format!("0x{}", "11".repeat(20)),
                crate::send::evm::TransferCall {
                    to: format!("0x{}", "22".repeat(20)),
                    value: 1000000000000000,
                    data: Vec::new(),
                },
                None,
                Some(EvmCustomFeeConfiguration {
                    max_fee_per_gas_gwei: "5".into(),
                    max_priority_fee_per_gas_gwei: "1".into(),
                }),
            )
            .await
            .unwrap();
        let total = 36_000 * 5_000_000_000_u128 + L1_FEE + OPERATOR_FEE;
        let crate::send::preview_types::SendFeeTerms::Evm { terms } = &preview.terms else {
            panic!("EVM terms");
        };
        assert_eq!(terms.gas_limit, 36_000);
        assert_eq!(terms.max_fee_per_gas_gwei, "5");
        assert_eq!(terms.max_priority_fee_per_gas_gwei, "1");
        assert_eq!(
            preview.estimated_network_fee,
            crate::amount::decimal::from_units(total, 18)
        );
        assert_eq!(
            preview.max_sendable,
            crate::amount::decimal::from_units(BALANCE - total, 18)
        );

        let calls = calls(&server).await;
        let estimate = calls
            .iter()
            .find(|call| call["method"] == "eth_estimateGas")
            .unwrap();
        assert_eq!(estimate["params"][0]["maxFeePerGas"], "0x12a05f200");
        assert_eq!(estimate["params"][0]["maxPriorityFeePerGas"], "0x3b9aca00");
        let oracle_calls: Vec<_> = calls
            .iter()
            .filter(|call| call["method"] == "eth_call")
            .collect();
        assert_eq!(oracle_calls.len(), 2);
        for call in &oracle_calls {
            assert_eq!(
                call["params"][0]["to"],
                "0x420000000000000000000000000000000000000F"
            );
            assert_eq!(call["params"][1], "latest");
        }
        // This unsigned EIP-1559 native transfer is 51 bytes; the oracle adds
        // signature overhead itself. Operator fees reserve the full gas limit.
        for data in [
            format!("0xf1c7a58b{:064x}", 51),
            format!("0x275aedd2{:064x}", 36_000),
        ] {
            assert!(
                oracle_calls
                    .iter()
                    .any(|call| call["params"][0]["data"] == data),
                "missing oracle call {data}"
            );
        }
    }

    #[tokio::test]
    async fn unreadable_world_chain_oracle_fees_refuse_the_quote() {
        for failed in ["f1c7a58b", "275aedd2", "short-word"] {
            let server = node(21_000, Some(failed)).await;
            let result = service(&server, Chain::WorldChain)
                .fetch_evm_send_preview(
                    Chain::WorldChain,
                    format!("0x{}", "11".repeat(20)),
                    crate::send::evm::TransferCall {
                        to: format!("0x{}", "22".repeat(20)),
                        value: 1000000000000000,
                        data: Vec::new(),
                    },
                    None,
                    None,
                )
                .await;
            assert!(
                result.is_err(),
                "{failed} must not become an incomplete fee quote"
            );
            assert!(
                calls(&server)
                    .await
                    .iter()
                    .any(|call| call["method"] == "eth_call")
            );
        }
    }
}

mod shared_preview {
    //! Exercise app-facing adapters through protocol fixtures, not their decoders.
    use super::*;
    use wiremock::matchers::{body_partial_json, method};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn service(chain: crate::registry::Chain, server: &MockServer) -> Arc<WalletService> {
        WalletService::serving(vec![ChainEndpoints {
            capabilities: EndpointCapability::ALL.to_vec(),
            chain_id: chain,
            endpoints: vec![server.uri()],
        }])
        .unwrap()
    }

    /// A node holding `lamports` for the sender, at mainnet's rent exemption
    /// of an empty account before its rent was lowered.
    async fn solana_node(server: &MockServer, lamports: u64) {
        server.reset().await;
        for (method_name, result) in [
            ("getBalance", json!({"value": lamports})),
            ("getMinimumBalanceForRentExemption", json!(890_880)),
        ] {
            Mock::given(method("POST"))
                .and(body_partial_json(json!({"method": method_name})))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_json(json!({"jsonrpc":"2.0","id":1,"result":result})),
                )
                .mount(server)
                .await;
        }
    }

    #[tokio::test]
    async fn simple_preview_subtracts_native_fee_and_propagates_unread_balance() {
        let server = MockServer::start().await;
        let svc = service(crate::registry::Chain::Solana, &server);
        solana_node(&server, 2_000_000_000).await;
        let preview = svc
            .fetch_shared_send_preview(crate::registry::Chain::Solana, "sender".into())
            .await
            .unwrap();
        assert_eq!(preview.estimated_network_fee, "0.000005");
        assert_eq!(preview.max_sendable, "1.999995");
        server.reset().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"unavailable"}}),
            ))
            .mount(&server)
            .await;
        assert!(
            svc.fetch_shared_send_preview(crate::registry::Chain::Solana, "sender".into())
                .await
                .is_err()
        );
        assert!(
            svc.fetch_shared_send_preview(crate::registry::Chain::Ethereum, "sender".into())
                .await
                .is_err()
        );
    }

    /// The SOL maximum is one a transfer sends: the balance less the fee,
    /// which empties the account, only while the fee leaves at least an
    /// empty account's rent exemption; below that, nothing can be sent.
    #[tokio::test]
    async fn the_sol_maximum_is_what_a_transfer_can_send() {
        let server = MockServer::start().await;
        let svc = service(crate::registry::Chain::Solana, &server);
        for (lamports, maximum) in [
            (0, "0"),
            (5_000, "0"),
            (895_879, "0"),
            (895_880, "0.00089088"),
            (895_881, "0.000890881"),
        ] {
            solana_node(&server, lamports).await;
            let preview = svc
                .fetch_shared_send_preview(crate::registry::Chain::Solana, "sender".into())
                .await
                .unwrap();
            assert_eq!(preview.max_sendable, maximum, "{lamports}");
            assert_eq!(preview.estimated_network_fee, "0.000005");
        }
    }
}
